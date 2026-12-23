import { useSyncExternalStore } from "react";
import { signOutFailed, subscribeSignOutFailed } from "./sign-out-failed";

export const useSignOutFailed = (): boolean =>
  useSyncExternalStore(subscribeSignOutFailed, signOutFailed, () => false);
