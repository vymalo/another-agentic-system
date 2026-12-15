/*
 * What this browser remembers of its push device (ADR 0077): the id the orchestrator gave it when it registered, and a
 * digest of the subscription's endpoint so a changed subscription is told from an unchanged one. The endpoint itself is
 * an address that pushes to this device and is never kept here, as the orchestrator never returns it.
 */
const DEVICE = "vymalo.push.device";
const DIGEST = "vymalo.push.digest";
const DISMISSED = "vymalo.push.dismissed";

const store = (): Storage | null => {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
};

const read = (key: string): string | undefined => store()?.getItem(key) ?? undefined;
const write = (key: string, value: string | undefined) => {
  try {
    if (value === undefined) store()?.removeItem(key);
    else store()?.setItem(key, value);
  } catch {
    // a browser that refuses storage keeps nothing: the device registers again at the next load
  }
};

/** The id of this browser as a push device, once it registered: what `connectThread` sends as `deviceId`. */
export const storedDeviceId = (): string | undefined => read(DEVICE);
export const storedDigest = (): string | undefined => read(DIGEST);

export function rememberDevice(id: string, digest: string) {
  write(DEVICE, id);
  write(DIGEST, digest);
}

export function forgetDevice() {
  write(DEVICE, undefined);
  write(DIGEST, undefined);
}

/** The person said "not now" to the prompt: it is not shown again in this browser. */
export const promptDismissed = (): boolean => read(DISMISSED) === "1";
export const dismissPrompt = () => write(DISMISSED, "1");
export const clearDismissal = () => write(DISMISSED, undefined);
