# Nothing is rebuilt

Part of [Releases](../releases.md). A release commit changes only the changelog and version files, which neither image workflow's paths list. So for each image `release.yml` takes the newest commit at or before the tag that changed that workflow's `on.push.paths` (`cargo xtask ci release-source` reads them from the workflow). It has the same tree under those paths as the tag.

The release waits for that commit's `sha-<7>`, pushed only after its checks passed, and refuses an image whose `org.opencontainers.image.revision` label is another commit. For the web it also refuses an export that does not inline that commit and `/oauth2/start` (`NEXT_PUBLIC_SIGN_IN_PATH`, the one build-time value the chart needs). Then it copies the image **by digest**.

If it is refused, re-run the failed jobs, then `workflow_dispatch` with the tag.
