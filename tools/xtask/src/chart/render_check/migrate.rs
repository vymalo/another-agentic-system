//! The Job that moves the directory store's files into the bucket (ADR 0058, A5.4):
//! `orchestrator.artifacts.migrate`, off by default.
//!
//! Off: nothing of it is rendered. On: one hook Job (post-install, post-upgrade, after the bucket
//! Job) that runs the pinned orchestrator image's `artifacts migrate --from fs --to s3`, mounts the
//! KEPT claim of the directory store READ-ONLY and, of a Secret of its own, the two S3 credentials
//! and nothing else, with the orchestrator's security context, and with a ConfigMap of its own that
//! says `s3`. It has two orders (the one that matters is the first): BEFORE the orchestrator is
//! switched (`store: fs`, the S3 target on beside it, the Job scheduled beside the orchestrator's
//! pod because the claim is ReadWriteOnce), and AFTER (`store: s3`, the Job copies only the delta).

use anyhow::{Context, Result};

use super::text::{
    awk_out, config_of, count, doc, has, images, images_ok, lacks, literal_secret_env,
};
use super::{Chart, Plan};
use super::{diff, grep, pipe, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let rf_values = file("tests/rustfs.values.yaml");
    let mg_values = file("tests/migrate.values.yaml");
    let mb_values = file("tests/migrate-before.values.yaml");
    let ma_values = file("tests/migrate-allow-empty.values.yaml");
    plan.require(spec(&["-f", &rf_values]));
    plan.check(
        "migrate off (default): no Job of it and no word of it anywhere",
        spec(&["-f", &rf_values]),
        |out| lacks(out, "artifacts-migrate|artifacts migrate"),
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "migrate off (default): values.yaml has it off, and an empty claim is not accepted",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                Ok(grep(
                    &["-qx"],
                    "      enabled: false",
                    &grep(&["-A3"], "^    migrate:", &values)?.1,
                )?
                .0 && grep(
                    &["-qx"],
                    "      allowEmpty: false",
                    &grep(&["-A12"], "^    migrate:", &values)?.1,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &rf_values, "-f", &mg_values]));
    plan.runs("migrate on (after the switch): the orchestrator's configuration is the one without it, byte for byte (no key for the pinned image to refuse)", vec![spec(&["-f", &rf_values, "-f", &mg_values]), spec(&["-f", &rf_values])], |r| Ok(config_of(&r[0].out, "config.yaml") == config_of(&r[1].out, "config.yaml")));
    plan.runs("migrate on (after the switch): nothing of the render without it is changed or removed (the Job, its ConfigMap and ExternalSecret and one line of RustFS's policy are additions: the orchestrator's pod is not restarted by it)", vec![spec(&["-f", &rf_values]), spec(&["-f", &rf_values, "-f", &mg_values])], |r| only_additions(&r[0].out, &r[1].out));
    plan.check("migrate on: a Job of its own, a hook after every sync and after the bucket Job (weight 10, an Argo CD wave of 10), recreated each time", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let job = &mig_job(out); Ok(has(job, "^kind: Job$")? && has(job, "helm.sh/hook: post-install,post-upgrade$")? && has(job, r#"helm.sh/hook-weight: "10"$"#)? && has(job, "helm.sh/hook-delete-policy: before-hook-creation$")? && has(job, r#"argocd.argoproj.io/sync-wave: "10"$"#)?) });
    plan.check("migrate on: the report stays readable after success (no hook-succeeded deletion), and goes after a week", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let job = &mig_job(out); Ok(lacks(job, "hook-delete-policy:.*hook-(succeeded|failed)")? && has(job, "^  ttlSecondsAfterFinished: 604800$")?) });
    plan.check("migrate on: two retries, and a deadline (30 minutes) so a claim that is not there fails the sync instead of hanging it", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let job = &mig_job(out); Ok(has(job, "^  backoffLimit: 2$")? && has(job, "^  activeDeadlineSeconds: 1800$")? && has(job, "restartPolicy: Never$")?) });
    plan.check(
        "migrate on: the image is the orchestrator's, the pinned one",
        spec(&["-f", &rf_values, "-f", &mg_values]),
        |out| {
            let job = &mig_job(out);
            Ok({
                let orchestrator = images(&doc(out, "Deployment", "another-agentic-orchestrator"));
                !orchestrator.is_empty() && orchestrator == images(job)
            })
        },
    );
    plan.check(
        "migrate on: every image of the render is still pinned",
        spec(&["-f", &rf_values, "-f", &mg_values]),
        images_ok,
    );
    plan.check("migrate on: the command is exactly artifacts migrate --from fs --to s3 --fs-root <the claim's mount>, no --dry-run and no --allow-empty", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let job = &mig_job(out); Ok(mig_args(job)? == "artifacts migrate --from fs --to s3 --fs-root /var/lib/orchestrator/artifacts ") });
    plan.check("migrate on: it reads the ConfigMap of its own, and has no database URL, token or secret-named variable", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let job = &mig_job(out); Ok(has(job, "name: ORCH_CONFIG_FILE$")? && has(job, "value: /etc/orchestrator/config.yaml$")? && lacks(job, "DATABASE_URL|secretKeyRef|valueFrom")? && has(&grep(&["-A2"], "^        - name: config$", job)?.1, "name: another-agentic-artifacts-migrate$")?) });
    plan.check("migrate on: the claim is the kept one of the directory store, by its name, mounted read-only twice (the volume and the mount)", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let job = &mig_job(out); Ok(has(&grep(&["-A3"], "persistentVolumeClaim:", job)?.1, "claimName: another-agentic-artifacts$")? && has(&grep(&["-A3"], "persistentVolumeClaim:", job)?.1, "readOnly: true$")? && has(&grep(&["-B1", "-A2"], "mountPath: /var/lib/orchestrator/artifacts$", job)?.1, "readOnly: true$")?) });
    plan.check("migrate on: of the Job's own Secret, the two S3 credentials and nothing else (no thread-tools key, no token, no database)", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let job = &mig_job(out); Ok(has(job, "secretName: another-agentic-artifacts-migrate$")? && count(job, "^ +- key: ", 2)? && has(job, "^ +- key: artifacts-s3-access-key-id$")? && has(job, "^ +- key: artifacts-s3-secret-access-key$")? && lacks(job, "thread-tools-secret|model-api-key|sharing-secret|name: db$|/run/secrets/db|secretName: another-agentic-orchestrator")?) });
    plan.check("migrate on: the Job's Secret is filled by an ExternalSecret of its own with the two properties of the orchestrator's S3 credentials and no other", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-artifacts-migrate"); Ok(count(sec, "^ +- secretKey: ", 2)? && has(sec, "secretKey: artifacts-s3-access-key-id$")? && has(sec, "secretKey: artifacts-s3-secret-access-key$")? && has(sec, "property: artifacts_s3_access_key_id$")? && has(sec, "property: artifacts_s3_secret_access_key$")? && has(sec, "name: ssegning-aws$")? && has(sec, "name: another-agentic-artifacts-migrate$")?) });
    plan.check("migrate on: the pod is the orchestrator's shape: non-root 65532, RuntimeDefault, no service account token, read-only root, nothing added", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let job = &mig_job(out); Ok(has(job, "runAsNonRoot: true$")? && has(job, "runAsUser: 65532$")? && has(job, "type: RuntimeDefault$")? && has(job, "automountServiceAccountToken: false$")? && has(job, "readOnlyRootFilesystem: true$")? && has(job, "allowPrivilegeEscalation: false$")? && has(job, r#"drop: \["ALL"\]$"#)? && lacks(job, "privileged|hostPath|hostNetwork|add:")?) });
    plan.check(
        "migrate on: it has resources, with a memory limit (it holds one file at a time)",
        spec(&["-f", &rf_values, "-f", &mg_values]),
        |out| {
            let job = &mig_job(out);
            Ok(has(job, "^ +memory: 512Mi$")? && has(job, "^ +memory: 128Mi$")?)
        },
    );
    plan.check("migrate on (after the switch): the directory store's claim is still not rendered, and the orchestrator still does not mount it", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-orchestrator"); Ok(!sec.is_empty() && lacks(out, "^kind: PersistentVolumeClaim$")? && lacks(sec, "another-agentic-artifacts|mountPath: /var/lib/orchestrator/artifacts")?) });
    plan.check("migrate on (after the switch): the Job has no pod affinity of its own (nothing holds the claim any more)", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let job = &mig_job(out); lacks(job, "^ +affinity:") });
    plan.check(
        "migrate on (after the switch): the Job's configuration says s3 with the credential files",
        spec(&["-f", &rf_values, "-f", &mg_values]),
        |out| {
            let jcfg = &mig_config(out)?;
            Ok(has(jcfg, "^  store: s3$")?
                && lacks(jcfg, "^  fs:|store: fs")?
                && has(
                    jcfg,
                    "^ +file: /run/secrets/orchestrator/artifacts-s3-access-key-id$",
                )?
                && has(
                    jcfg,
                    "^ +file: /run/secrets/orchestrator/artifacts-s3-secret-access-key$",
                )?)
        },
    );
    plan.runs("migrate on (after the switch): the Job's bucket, region and endpoint are the orchestrator's", vec![spec(&["-f", &rf_values, "-f", &mg_values]), spec(&["-f", &rf_values, "-f", &mg_values])], |r| same_s3_address(&mig_config(&r[0].out)?, &config_of(&r[1].out, "config.yaml")));
    plan.check("migrate on: the Job's configuration has a literal value for no secret (every one is a file reference)", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let jcfg = &mig_config(out)?; Ok(lacks(jcfg, "^ *(secret|apiKey|bearer|token|password|accessKeyId|secretAccessKey|previousSecret): .+")? && has(jcfg, "^ +file: /run/secrets/db/uri$")?) });
    plan.check(
        "migrate on: no secret-named variable has a literal value",
        spec(&["-f", &rf_values, "-f", &mg_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check(
        "migrate on: no Secret object, no token-looking value",
        spec(&["-f", &rf_values, "-f", &mg_values]),
        |out| {
            lacks(
                out,
                "^kind: Secret$|(ghp_|github_pat_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16})",
            )
        },
    );
    plan.check("migrate on: RustFS admits the Job beside the orchestrator and the bucket Job, on 9000, and still no one else", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { let sec = &doc(out, "NetworkPolicy", "another-agentic-rustfs"); Ok(has(sec, "component: artifacts-migrate$")? && has(sec, "component: orchestrator$")? && has(sec, "component: rustfs-bucket$")? && has(sec, "port: 9000$")? && lacks(sec, "component: (edge|web|oauth2-proxy|chat|browser|coder)$")?) });
    plan.check("migrate on: the Job has no policy of its own to widen (it opens no port); the policies are the RustFS one more", spec(&["-f", &rf_values, "-f", &mg_values]), |out| { count(out, "^kind: NetworkPolicy$", 6) });
    // Large numbers survive the round trip through the Job's own ConfigMap (YAML parsed and written by Helm).
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &mg_values,
        "--set",
        "orchestrator.artifacts.maxPerJobBytes=4294967296",
    ]));
    plan.check("migrate on: a large number of the configuration is written whole in the Job's (no exponent)", spec(&["-f", &rf_values, "-f", &mg_values, "--set", "orchestrator.artifacts.maxPerJobBytes=4294967296"]), |out| { let jcfg = &mig_config(out)?; has(jcfg, "^  maxPerJobBytes: 4294967296$") });
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &mg_values,
        "--set",
        "orchestrator.artifacts.migrate.dryRun=true",
    ]));
    plan.check("migrate on with dryRun: the same command with --dry-run last", spec(&["-f", &rf_values, "-f", &mg_values, "--set", "orchestrator.artifacts.migrate.dryRun=true"]), |out| { let job = &mig_job(out); Ok(mig_args(job)? == "artifacts migrate --from fs --to s3 --fs-root /var/lib/orchestrator/artifacts --dry-run ") });
    plan.require(spec(&[
        "-f", &rf_values, "-f", &mg_values, "-f", &ma_values,
    ]));
    plan.check("migrate on with allowEmpty: the same command with --allow-empty last", spec(&["-f", &rf_values, "-f", &mg_values, "-f", &ma_values]), |out| { let job = &mig_job(out); Ok(mig_args(job)? == "artifacts migrate --from fs --to s3 --fs-root /var/lib/orchestrator/artifacts --allow-empty ") });
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &mg_values,
        "-f",
        &ma_values,
        "--set",
        "orchestrator.artifacts.migrate.dryRun=true",
    ]));
    plan.check("migrate on with both: --dry-run then --allow-empty", spec(&["-f", &rf_values, "-f", &mg_values, "-f", &ma_values, "--set", "orchestrator.artifacts.migrate.dryRun=true"]), |out| { let job = &mig_job(out); Ok(mig_args(job)? == "artifacts migrate --from fs --to s3 --fs-root /var/lib/orchestrator/artifacts --dry-run --allow-empty ") });
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &mg_values,
        "--set",
        "orchestrator.artifacts.migrate.activeDeadlineSeconds=7200",
        "--set",
        "orchestrator.artifacts.migrate.resources.limits.memory=2Gi",
    ]));
    plan.check(
        "migrate on with a longer deadline and more memory: they are written",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &mg_values,
            "--set",
            "orchestrator.artifacts.migrate.activeDeadlineSeconds=7200",
            "--set",
            "orchestrator.artifacts.migrate.resources.limits.memory=2Gi",
        ]),
        |out| {
            let job = &mig_job(out);
            Ok(has(job, "^  activeDeadlineSeconds: 7200$")? && has(job, "^ +memory: 2Gi$")?)
        },
    );
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &mg_values,
        "--set",
        "networkPolicy.enabled=false",
    ]));
    plan.check(
        "migrate on without network policies: the Job is rendered and no policy is",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &mg_values,
            "--set",
            "networkPolicy.enabled=false",
        ]),
        |out| Ok(has(out, "^kind: Job$")? && lacks(out, "^kind: NetworkPolicy$")?),
    );
    plan.require(spec(&[
        "-f",
        &mg_values,
        "--set",
        "rustfs.enabled=false",
        "--set",
        "orchestrator.artifacts.s3.bucket=agentic-files",
        "--set",
        "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
    ]));
    plan.check(
        "migrate on another S3 server: the Job is rendered, and RustFS and its policy are not",
        spec(&[
            "-f",
            &mg_values,
            "--set",
            "rustfs.enabled=false",
            "--set",
            "orchestrator.artifacts.s3.bucket=agentic-files",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
        ]),
        |out| {
            let job = &mig_job(out);
            Ok(has(job, "^kind: Job$")? && lacks(out, "rustfs")?)
        },
    );
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &mg_values,
        "--set",
        "podLabels.team=agents",
        "--set",
        "podAnnotations.note=x",
    ]));
    plan.check(
        "migrate on: the pod labels and annotations of the release reach the Job's pod",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &mg_values,
            "--set",
            "podLabels.team=agents",
            "--set",
            "podAnnotations.note=x",
        ]),
        |out| {
            let job = &mig_job(out);
            Ok(has(job, "^        team: agents$")? && has(job, "^        note: x$")?)
        },
    );
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &mg_values,
        "--set",
        "externalSecrets.enabled=false",
    ]));
    plan.check("migrate on with externalSecrets.enabled=false: the Job is rendered with its Secret named, and no ExternalSecret is", spec(&["-f", &rf_values, "-f", &mg_values, "--set", "externalSecrets.enabled=false"]), |out| { Ok(has(out, "secretName: another-agentic-artifacts-migrate$")? && lacks(out, "^kind: ExternalSecret$")?) });
    // BEFORE the switch (the order that matters): the orchestrator still serves from the directory while the Job copies into the bucket.
    plan.require(spec(&["-f", &mb_values]));
    plan.check("migrate before the switch: the orchestrator's configuration still says fs, with the directory and no s3", spec(&["-f", &mb_values]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(has(cfg, "^  store: fs$")? && has(cfg, r#"^  fs: \{ root: /var/lib/orchestrator/artifacts \}$"#)? && lacks(cfg, "s3")?) });
    plan.check("migrate before the switch: the orchestrator still mounts the claim, read-write, and gets no S3 credential", spec(&["-f", &mb_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-orchestrator"); Ok(has(sec, "claimName: another-agentic-artifacts$")? && lacks(&grep(&["-A3"], "claimName: another-agentic-artifacts$", sec)?.1, "readOnly")? && has(&grep(&["-B1", "-A2"], "mountPath: /var/lib/orchestrator/artifacts$", sec)?.1, "name: artifacts$")? && lacks(&grep(&["-B1", "-A2"], "mountPath: /var/lib/orchestrator/artifacts$", sec)?.1, "readOnly")? && lacks(sec, "artifacts-s3")?) });
    plan.check("migrate before the switch: the claim is rendered, and the orchestrator's ExternalSecret carries no S3 credential", spec(&["-f", &mb_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator"); Ok(has(out, "^kind: PersistentVolumeClaim$")? && !sec.is_empty() && lacks(sec, "artifacts")?) });
    plan.check("migrate before the switch: the Job's configuration says s3 and has no directory, whatever the orchestrator's says", spec(&["-f", &mb_values]), |out| { let jcfg = &mig_config(out)?; Ok(has(jcfg, "^  store: s3$")? && lacks(jcfg, "^  fs:|store: fs")?) });
    plan.check("migrate before the switch: the Job's bucket is RustFS's, the endpoint its Service, with the two credential files", spec(&["-f", &mb_values]), |out| { let jcfg = &mig_config(out)?; Ok(has(jcfg, "^    bucket: artifacts$")? && has(jcfg, r#"^    endpoint: http://another-agentic-rustfs\.another-agentic-system\.svc:9000$"#)? && has(jcfg, "^    region: us-east-1$")? && has(jcfg, "^ +file: /run/secrets/orchestrator/artifacts-s3-access-key-id$")?) });
    plan.require(spec(&["-f", &rf_values]));
    plan.require(spec(&["-f", &mb_values]));
    plan.runs("migrate before the switch: the bucket is exactly the one the switch writes (the same bucket, region, endpoint and prefix as the render of store: s3)", vec![spec(&["-f", &mb_values]), spec(&["-f", &rf_values])], |r| same_s3_address(&mig_config(&r[0].out)?, &config_of(&r[1].out, "config.yaml")));
    plan.check("migrate before the switch: the Job is scheduled beside the orchestrator's pod (a required pod affinity on the node), because the claim is ReadWriteOnce", spec(&["-f", &mb_values]), |out| { let job = &mig_job(out); Ok(has(&awk_out("/^      affinity:$/,0", job)?, "^ +requiredDuringSchedulingIgnoredDuringExecution:$")? && has(&awk_out("/^      affinity:$/,0", job)?, "app.kubernetes.io/component: orchestrator$")? && has(&awk_out("/^      affinity:$/,0", job)?, "app.kubernetes.io/instance: another-agentic-system$")? && has(&awk_out("/^      affinity:$/,0", job)?, "topologyKey: kubernetes.io/hostname$")? && has(job, "^ +podAffinity:$")? && lacks(job, "preferredDuring|podAntiAffinity")?) });
    plan.check("migrate before the switch: the claim is the same one the orchestrator holds, mounted read-only by the Job twice", spec(&["-f", &mb_values]), |out| { let job = &mig_job(out); Ok(has(&grep(&["-A3"], "persistentVolumeClaim:", job)?.1, "claimName: another-agentic-artifacts$")? && has(&grep(&["-A3"], "persistentVolumeClaim:", job)?.1, "readOnly: true$")? && has(&grep(&["-B1", "-A2"], "mountPath: /var/lib/orchestrator/artifacts$", job)?.1, "readOnly: true$")?) });
    plan.check("migrate before the switch: of the Job's own Secret, the two S3 credentials and nothing else", spec(&["-f", &mb_values]), |out| { let job = &mig_job(out); Ok(has(job, "secretName: another-agentic-artifacts-migrate$")? && count(job, "^ +- key: ", 2)? && has(job, "^ +- key: artifacts-s3-access-key-id$")? && has(job, "^ +- key: artifacts-s3-secret-access-key$")? && lacks(job, "thread-tools-secret|model-api-key|name: db$|/run/secrets/db|secretName: another-agentic-orchestrator")?) });
    plan.check("migrate before the switch: the Job has an ExternalSecret of its own for them (the orchestrator's has none), on the same two AWS properties", spec(&["-f", &mb_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-artifacts-migrate"); Ok(has(sec, "property: artifacts_s3_access_key_id$")? && has(sec, "property: artifacts_s3_secret_access_key$")? && count(sec, "^ +- secretKey: ", 2)?) });
    plan.check("migrate before the switch: the same pod shape, command and report as after (non-root, read-only root, nothing added)", spec(&["-f", &mb_values]), |out| { let job = &mig_job(out); Ok(mig_args(job)? == "artifacts migrate --from fs --to s3 --fs-root /var/lib/orchestrator/artifacts " && has(job, "runAsUser: 65532$")? && has(job, "readOnlyRootFilesystem: true$")? && lacks(job, "privileged|hostPath|hostNetwork|add:")?) });
    plan.check(
        "migrate before the switch: every image is still pinned",
        spec(&["-f", &mb_values]),
        images_ok,
    );
    plan.check(
        "migrate before the switch: no secret-named variable has a literal value",
        spec(&["-f", &mb_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check(
        "migrate before the switch: no Secret object, no token-looking value",
        spec(&["-f", &mb_values]),
        |out| {
            lacks(
                out,
                "^kind: Secret$|(ghp_|github_pat_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16})",
            )
        },
    );
    plan.check("migrate before the switch: RustFS (the target) admits the orchestrator's pods, the bucket Job and the migration Job on 9000, and no one else", spec(&["-f", &mb_values]), |out| { let sec = &doc(out, "NetworkPolicy", "another-agentic-rustfs"); Ok(has(sec, "component: artifacts-migrate$")? && has(sec, "component: orchestrator$")? && has(sec, "component: rustfs-bucket$")? && has(sec, "port: 9000$")? && lacks(sec, "component: (edge|web|oauth2-proxy|chat|browser|coder)$")?) });
    plan.require(spec(&[
        "-f",
        &mb_values,
        "--set",
        "orchestrator.artifacts.migrate.dryRun=true",
    ]));
    plan.check("migrate before the switch with dryRun (possible now: the plan before anything moves): the command ends with --dry-run", spec(&["-f", &mb_values, "--set", "orchestrator.artifacts.migrate.dryRun=true"]), |out| { let job = &mig_job(out); Ok(mig_args(job)? == "artifacts migrate --from fs --to s3 --fs-root /var/lib/orchestrator/artifacts --dry-run ") });
    plan.require(spec(&["-f", &mb_values, "--set-json", r#"affinity={"nodeAffinity":{"requiredDuringSchedulingIgnoredDuringExecution":{"nodeSelectorTerms":[{"matchExpressions":[{"key":"disk","operator":"Exists"}]}]}}}"#, "--set", "nodeSelector.pool=agents", "--set-json", r#"tolerations=[{"key":"x","operator":"Exists"}]"#]));
    plan.check("migrate before the switch: the release's own affinity, node selector and tolerations are kept, and the pod affinity is added to them", spec(&["-f", &mb_values, "--set-json", r#"affinity={"nodeAffinity":{"requiredDuringSchedulingIgnoredDuringExecution":{"nodeSelectorTerms":[{"matchExpressions":[{"key":"disk","operator":"Exists"}]}]}}}"#, "--set", "nodeSelector.pool=agents", "--set-json", r#"tolerations=[{"key":"x","operator":"Exists"}]"#]), |out| { let job = &mig_job(out); Ok(has(job, "^ +nodeAffinity:$")? && has(job, "^ +podAffinity:$")? && has(job, "^      nodeSelector:$")? && has(job, "^ +pool: agents$")? && has(job, "^      tolerations:$")?) });
    // The database cluster is placed like the other pods when the release has a node selector and tolerations, and carries no `affinity` otherwise.
    plan.require(spec(&[]));
    plan.check(
        "database cluster: no affinity key in the default render",
        spec(&[]),
        |out| lacks(out, "^  affinity:$"),
    );
    plan.require(spec(&["--set", "nodeSelector.workload=another", "--set-json", r#"tolerations=[{"key":"workload","operator":"Equal","value":"another","effect":"NoSchedule"}]"#]));
    plan.check("database cluster: the release's node selector and tolerations are in spec.affinity", spec(&["--set", "nodeSelector.workload=another", "--set-json", r#"tolerations=[{"key":"workload","operator":"Equal","value":"another","effect":"NoSchedule"}]"#]), |out| { let sec = &doc(out, "Cluster", "another-agentic-db"); Ok(has(sec, "^  affinity:$")? && has(sec, "^      workload: another$")? && has(sec, "^        key: workload$")?) });
    // The orchestrator is not touched by turning the Job on when the S3 target is not RustFS: its Deployment, ConfigMap and ExternalSecret are byte for byte the same.
    plan.require(spec(&[
        "--set",
        "orchestrator.artifacts.s3.bucket=agentic-files",
        "--set",
        "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
    ]));
    plan.require(spec(&[
        "--set",
        "orchestrator.artifacts.s3.bucket=agentic-files",
        "--set",
        "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
        "--set",
        "orchestrator.artifacts.migrate.enabled=true",
    ]));
    plan.runs("migrate before the switch on another S3 server: the Job is rendered and is the only addition besides its ConfigMap and ExternalSecret (the orchestrator is byte for byte the same, so not restarted)", vec![spec(&["--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org"]), spec(&["--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org", "--set", "orchestrator.artifacts.migrate.enabled=true"])], |r| only_additions(&r[0].out, &r[1].out));
    plan.check("migrate before the switch on another S3 server: the Job's bucket and endpoint are that server's, and RustFS is not rendered", spec(&["--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org", "--set", "orchestrator.artifacts.migrate.enabled=true"]), |out| { let jcfg = &mig_config(out)?; Ok(has(jcfg, "^    bucket: agentic-files$")? && has(jcfg, "^    endpoint: https://s3.example.org$")? && lacks(out, "rustfs")?) });
    plan.runs("migrate before the switch: the orchestrator's Deployment does not change when the Job is turned on", vec![spec(&["--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org"]), spec(&["--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org", "--set", "orchestrator.artifacts.migrate.enabled=true"])], |r| { let of = |out: &str| doc(out, "Deployment", "another-agentic-orchestrator"); Ok(!of(&r[1].out).is_empty() && of(&r[0].out) == of(&r[1].out)) });
    plan.runs("migrate before the switch: the orchestrator's ConfigMap does not change when the Job is turned on", vec![spec(&["--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org"]), spec(&["--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org", "--set", "orchestrator.artifacts.migrate.enabled=true"])], |r| { let of = |out: &str| doc(out, "ConfigMap", "another-agentic-orchestrator"); Ok(!of(&r[1].out).is_empty() && of(&r[0].out) == of(&r[1].out)) });
    plan.runs("migrate before the switch: the orchestrator's ExternalSecret does not change when the Job is turned on", vec![spec(&["--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org"]), spec(&["--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org", "--set", "orchestrator.artifacts.migrate.enabled=true"])], |r| { let of = |out: &str| doc(out, "ExternalSecret", "another-agentic-orchestrator"); Ok(!of(&r[1].out).is_empty() && of(&r[0].out) == of(&r[1].out)) });
    plan.refused_saying(
        "migrate.enabled needs a bucket to copy into",
        "migrate with the directory store and no S3 target (nothing to copy into)",
        spec(&["--set", "orchestrator.artifacts.migrate.enabled=true"]),
    );
    plan.refused_saying(
        "rustfs.enabled is the store of orchestrator.artifacts.store s3",
        "rustfs.enabled with the directory store and no migration (nothing would use it)",
        spec(&["--set", "rustfs.enabled=true"]),
    );
    plan.refused_saying(
        "orchestrator.artifacts.s3.bucket must be a bucket name",
        "migrate before the switch with a bucket name that is not one",
        spec(&[
            "--set",
            "orchestrator.artifacts.migrate.enabled=true",
            "--set",
            "orchestrator.artifacts.s3.bucket=Not_A_Bucket",
        ]),
    );
    plan.refused_saying("has a dot", "migrate before the switch with a bucket that has a dot and no endpoint (AWS virtual-hosted style)", spec(&["--set", "orchestrator.artifacts.migrate.enabled=true", "--set", "orchestrator.artifacts.s3.bucket=my.bucket"]));
    plan.refused_saying(
        "endpoint must be empty with rustfs.enabled",
        "migrate before the switch with RustFS and an endpoint of its own",
        spec(&[
            "-f",
            &mb_values,
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
        ]),
    );
    plan.refused_saying(
        "migrate.enabled must be true or false",
        "migrate.enabled as a string (the string false would be on)",
        spec(&[
            "-f",
            &rf_values,
            "--set-string",
            "orchestrator.artifacts.migrate.enabled=false",
        ]),
    );
    plan.refused_saying(
        "migrate.dryRun must be true or false",
        "migrate.dryRun as a string (the string false would be on)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &mg_values,
            "--set-string",
            "orchestrator.artifacts.migrate.dryRun=false",
        ]),
    );
    plan.refused_saying(
        "migrate.allowEmpty must be true or false",
        "migrate.allowEmpty as a string (the string false would be on)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &mg_values,
            "--set-string",
            "orchestrator.artifacts.migrate.allowEmpty=false",
        ]),
    );
    plan.refused_saying(
        "migrate.activeDeadlineSeconds must be a whole number from 60 to 86400",
        "a migration deadline of 59 seconds",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &mg_values,
            "--set",
            "orchestrator.artifacts.migrate.activeDeadlineSeconds=59",
        ]),
    );
    plan.refused_saying(
        "migrate.activeDeadlineSeconds must be a whole number from 60 to 86400",
        "a migration deadline over a day",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &mg_values,
            "--set",
            "orchestrator.artifacts.migrate.activeDeadlineSeconds=86401",
        ]),
    );
    plan.refused_saying(
        "migrate.activeDeadlineSeconds must be a whole number",
        "a migration deadline that is not whole",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &mg_values,
            "--set-json",
            "orchestrator.artifacts.migrate.activeDeadlineSeconds=60.5",
        ]),
    );
    plan.refused_saying("externalSecrets.properties.artifactsS3AccessKeyId is required", "migrate before the switch with no property for the S3 credentials (the Job's Secret would be empty)", spec(&["-f", &mb_values, "--set", "externalSecrets.properties.artifactsS3AccessKeyId="]));
    plan.accepts(
        "a migration that is off does not read its deadline",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "orchestrator.artifacts.migrate.activeDeadlineSeconds=1",
        ]),
    );
    plan.accepts(
        "a migration that is off does not need the S3 credential properties on the directory store",
        spec(&[
            "--set",
            "externalSecrets.properties.artifactsS3AccessKeyId=",
        ]),
    );
    plan.require(spec(&[]));
}

/// The Job's document.
pub(super) fn mig_job(render: &str) -> String {
    doc(render, "Job", "another-agentic-artifacts-migrate")
}

/// The config.yaml of the Job's own ConfigMap.
pub(super) fn mig_config(render: &str) -> Result<String> {
    let program = r#"$0 == "  config.yaml: |" { on = 1; next }
on && /^  [^ ]/ { on = 0 }
on { sub(/^    /, ""); print }"#;
    awk_out(
        program,
        &doc(render, "ConfigMap", "another-agentic-artifacts-migrate"),
    )
}

/// The Job's `args`, each followed by a space.
fn mig_args(job: &str) -> Result<String> {
    let range = awk_out("/^          args:$/,/^          env:$/", job)?;
    Ok(range
        .lines()
        .filter_map(|line| line.trim_start_matches(' ').strip_prefix("- "))
        .map(|arg| format!("{arg} "))
        .collect())
}

/// Nothing of `off` is changed or removed in `on`: `diff` has only additions.
fn only_additions(off: &str, on: &str) -> Result<bool> {
    let changes = grep(&["-E"], "^[<>]", &diff(off, on)?)?.1;
    Ok(!grep(&["-Ev"], "^> ", &changes)?.0)
}

/// The bucket, region, endpoint and prefix of the `s3:` block of a configuration (quoted or not).
fn s3_address(config: &str) -> Result<String> {
    let program = r#"/^ *s3:$/ { match($0, /^ */); ind = RLENGTH; on = 1; next }
on { match($0, /^ */); if (RLENGTH <= ind) on = 0; else print }"#;
    let block = awk_out(program, config)?;
    let named = grep(&["-E"], "^ +(bucket|region|endpoint|prefix): ", &block)?.1;
    let bare: String = named
        .lines()
        .map(|line| format!("{}\n", line.trim_start_matches(' ').replace('"', "")))
        .collect();
    pipe("sort", &bare)
}

/// Two configurations name the same bucket, and there is one.
fn same_s3_address(one: &str, two: &str) -> Result<bool> {
    let first = s3_address(one)?;
    Ok(!first.is_empty() && first == s3_address(two)?)
}
