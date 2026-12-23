import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api/client";
import { storedDeviceId } from "../lib/device";
import {
  disablePush,
  enablePush,
  pushSupported,
  type Reason,
  SUBSCRIPTION_CHANGED,
  syncPush,
  vapidKey,
} from "../lib/web-push";

export type PushPhase =
  | "loading"
  /** This browser has no service worker, push manager or notifications (or the page is not a secure context). */
  | "unsupported"
  /** The deployment sends no Web Push. */
  | "not-offered"
  | "ready";

export type PushState = {
  phase: PushPhase;
  permission: NotificationPermission | null;
  /** This browser is registered as a push device. */
  enabled: boolean;
  busy: boolean;
  /** What the last action said, in words; null when it went well. */
  message: string | null;
  enable: () => Promise<boolean>;
  disable: () => Promise<void>;
  /** One push of `kind: test` to this device. */
  test: () => Promise<void>;
};

const WORDS: Record<Reason, string> = {
  "not-offered": "This deployment does not send notifications.",
  denied:
    "Notifications are blocked for this site. Allow them in the browser's settings, then try again.",
  dismissed: "The browser did not give permission. Nothing was turned on.",
  failed: "Notifications could not be turned on. Try again.",
};

/**
 * This browser's push device, for the prompt and the settings page. It never asks for a permission by itself: `enable` is
 * called from a click. When it mounts it reads the deployment's configuration and, for a browser that registered
 * before, makes the registration true again (`syncPush`).
 */
export function usePush(): PushState {
  const [phase, setPhase] = useState<PushPhase>("loading");
  const [permission, setPermission] = useState<NotificationPermission | null>(null);
  const [enabled, setEnabled] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const read = useCallback(() => {
    const granted = Notification.permission === "granted";
    setPermission(Notification.permission);
    setEnabled(granted && storedDeviceId() !== undefined);
  }, []);

  useEffect(() => {
    if (!pushSupported()) {
      setPhase("unsupported");
      return;
    }
    let cancelled = false;
    vapidKey()
      .then(async (key) => {
        if (cancelled) return;
        if (!key) return setPhase("not-offered");
        await syncPush();
        if (cancelled) return;
        read();
        setPhase("ready");
      })
      .catch(() => !cancelled && setPhase("not-offered"));
    const worker = navigator.serviceWorker;
    const onMessage = (event: MessageEvent) => {
      if (event.data?.type === SUBSCRIPTION_CHANGED) void syncPush().then(read);
    };
    worker.addEventListener("message", onMessage);
    return () => {
      cancelled = true;
      worker.removeEventListener("message", onMessage);
    };
  }, [read]);

  const enable = useCallback(async () => {
    setBusy(true);
    setMessage(null);
    const result = await enablePush();
    setBusy(false);
    read();
    if (!result.ok)
      setMessage(result.detail ? `${WORDS[result.reason]} ${result.detail}` : WORDS[result.reason]);
    return result.ok;
  }, [read]);

  const disable = useCallback(async () => {
    setBusy(true);
    setMessage(null);
    const ok = await disablePush();
    setBusy(false);
    read();
    if (!ok) setMessage("Notifications could not be turned off. Try again.");
  }, [read]);

  const test = useCallback(async () => {
    const deviceId = storedDeviceId();
    if (!deviceId) return;
    setBusy(true);
    setMessage(null);
    // a call that cannot be made at all throws (`rpc.ts`): it reads as a push that was not sent
    const sent = await api.sendTestPush({ deviceId }).catch(() => undefined);
    setBusy(false);
    if (sent && !sent.error) return;
    setMessage(
      sent?.response.status === 429
        ? "Too many test notifications. Wait a moment, then try again."
        : "The test notification was not sent. Try again.",
    );
  }, []);

  return { phase, permission, enabled, busy, message, enable, disable, test };
}

/**
 * Keeps a registered browser's registration true while the app is open: when it opens, and when the worker says the browser
 * changed the subscription (`pushsubscriptionchange`). Nothing happens, and nothing is asked, for a browser that never
 * registered.
 */
export function useKeepPush() {
  useEffect(() => {
    if (!pushSupported() || storedDeviceId() === undefined) return;
    void syncPush();
    const worker = navigator.serviceWorker;
    const onMessage = (event: MessageEvent) => {
      if (event.data?.type === SUBSCRIPTION_CHANGED) void syncPush();
    };
    worker.addEventListener("message", onMessage);
    return () => worker.removeEventListener("message", onMessage);
  }, []);
}
