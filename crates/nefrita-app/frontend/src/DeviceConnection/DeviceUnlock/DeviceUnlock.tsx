import { useState } from "react";
import type { ConnectedDeviceState } from "../../bindings/ConnectedDeviceState";
import type { DeviceUnlockError } from "../../bindings/DeviceUnlockError";
import type { UnlockAttempt } from "../../bindings/UnlockAttempt";
import type { UnlockStep } from "../../bindings/UnlockStep";
import { commandFailureMessage } from "../../commandFailureMessage";
import { logoutDevice, unlockDevice } from "../../commands/deviceUnlock";
import {
  commandInterruptedMessage,
  connectionLostMessage,
  deviceNotRecognizedMessage,
  noConnectedDeviceMessage,
  settingsUnreadableMessage,
  torProxyUnreachableMessage,
} from "../sharedFailureMessages";

type WalletSessionProgress =
  | { stage: "idle"; failureMessage: string | null }
  | { stage: "unlocking"; stepText: string }
  | { stage: "confirming-logout" }
  | { stage: "logging-out" };

const idleWithoutFailure: WalletSessionProgress = { stage: "idle", failureMessage: null };

const unlockedDeviceStates: ConnectedDeviceState[] = [
  "ready",
  "temporary-unlocked",
  "unlocked-possibly-temporary",
];

const pinEntryText = "Enter your PIN on the board.";

const temporaryWalletUnlockText = "Unlocking…";

export const unlockStepTexts: Record<UnlockStep, string> = {
  "pin-server-exchange": "Contacting the PIN server…",
  "pin-server-reply-check": "The board is checking the answer of the PIN server…",
  "refused-pin": "The board refused the PIN. Press continue on the board.",
};

const pinRefusedMessage =
  "The board refused the PIN. It shows how many attempts are left when you unlock it again.";

const walletErasedMessage = "The board refused the PIN three times in a row and erased its wallet.";

const temporaryWalletNotice =
  "This wallet is temporary: the board erases its recovery phrase when it is powered off or when you log out.";

const eraseConfirmation =
  "Logging out erases this temporary wallet. To use it again, you have to enter its recovery phrase on the board.";

const possiblyTemporaryWalletLogoutConfirmation =
  "If this wallet is temporary, logging out erases it. To use it again, you have to enter its recovery phrase on the board.";

export const unlockErrorMessages: Record<DeviceUnlockError, string> = {
  "settings-unreadable": settingsUnreadableMessage,
  "no-connected-device": noConnectedDeviceMessage,
  "connection-lost": connectionLostMessage,
  "device-not-answering":
    "The board did not answer in time. If it shows a menu or a message, go back to its main screen and try again.",
  "pin-entry-cancelled": "The PIN entry was cancelled on the board.",
  "network-mismatch":
    "The board is set to another network than the one the app used. Connect the board again and retry.",
  "temporary-wallet-in-use": "The temporary wallet of the board is in use by another connection.",
  "pin-server-exchange-failed":
    "The exchange with the PIN server failed. Check that the server is running and try again.",
  "pin-server-needs-tor":
    "The PIN server of the board can only be reached through Tor. Turn on Tor in Settings.",
  "pin-server-without-onion-url":
    "Tor is on, and the PIN server of the board has no onion URL. Turn off Tor in Settings, or give the board a PIN server with an onion URL.",
  "tor-proxy-unreachable": torProxyUnreachableMessage,
  "pin-server-misconfigured": "The PIN server set on the board is not valid.",
  "unsupported-pin-server-request":
    "The board asked for a PIN server request that the app does not support.",
  "device-rejected-request": "The board could not complete the request.",
  "device-not-recognized": deviceNotRecognizedMessage,
  "command-interrupted": commandInterruptedMessage,
};

const unknownUnlockFailureMessage = "The board could not be unlocked.";

const unknownLogoutFailureMessage = "The board could not be logged out.";

function unlockAttemptFailureMessage(unlockAttempt: UnlockAttempt): string | null {
  return unlockAttempt.outcome === "unlocked" ? null : pinRefusedMessage;
}

export function DeviceUnlock({
  deviceState,
  onDeviceStateChange,
  onUnlockingChange,
}: {
  deviceState: ConnectedDeviceState;
  onDeviceStateChange: (deviceState: ConnectedDeviceState, sectionChangeMessage?: string) => void;
  onUnlockingChange: (unlockInProgress: boolean) => void;
}) {
  const [walletSessionProgress, setWalletSessionProgress] =
    useState<WalletSessionProgress>(idleWithoutFailure);
  const walletUnlocked = unlockedDeviceStates.includes(deviceState);
  const hasTemporaryWallet = deviceState === "temporary" || deviceState === "temporary-unlocked";

  async function unlock() {
    const firstUnlockText = deviceState === "temporary" ? temporaryWalletUnlockText : pinEntryText;
    setWalletSessionProgress({ stage: "unlocking", stepText: firstUnlockText });
    onUnlockingChange(true);
    try {
      const unlockAttempt = await unlockDevice((unlockStep) =>
        setWalletSessionProgress({ stage: "unlocking", stepText: unlockStepTexts[unlockStep] }),
      );
      if (unlockAttempt.deviceState === "uninitialized") {
        setWalletSessionProgress(idleWithoutFailure);
        onDeviceStateChange(unlockAttempt.deviceState, walletErasedMessage);
      } else {
        setWalletSessionProgress({
          stage: "idle",
          failureMessage: unlockAttemptFailureMessage(unlockAttempt),
        });
        onDeviceStateChange(unlockAttempt.deviceState);
      }
    } catch (unlockFailure) {
      setWalletSessionProgress({
        stage: "idle",
        failureMessage: commandFailureMessage(
          unlockFailure,
          unlockErrorMessages,
          unknownUnlockFailureMessage,
        ),
      });
    } finally {
      onUnlockingChange(false);
    }
  }

  async function logOut() {
    setWalletSessionProgress({ stage: "logging-out" });
    try {
      const deviceStateAfterLogout = await logoutDevice();
      setWalletSessionProgress(idleWithoutFailure);
      onDeviceStateChange(deviceStateAfterLogout);
    } catch (logoutFailure) {
      setWalletSessionProgress({
        stage: "idle",
        failureMessage: commandFailureMessage(
          logoutFailure,
          unlockErrorMessages,
          unknownLogoutFailureMessage,
        ),
      });
    }
  }

  function askToLogOut() {
    if (deviceState === "ready") {
      logOut();
    } else {
      setWalletSessionProgress({ stage: "confirming-logout" });
    }
  }

  function cancelLogout() {
    setWalletSessionProgress(idleWithoutFailure);
  }

  function walletSessionStage() {
    switch (walletSessionProgress.stage) {
      case "idle":
        return walletUnlocked ? (
          <button type="button" onClick={askToLogOut}>
            Log out
          </button>
        ) : (
          <button type="button" onClick={unlock}>
            Unlock
          </button>
        );
      case "unlocking":
        return <p>{walletSessionProgress.stepText}</p>;
      case "confirming-logout":
        return deviceState === "temporary-unlocked" ? (
          <>
            <p>{eraseConfirmation}</p>
            <button type="button" onClick={logOut}>
              Erase the wallet
            </button>
            <button type="button" onClick={cancelLogout}>
              Keep the wallet
            </button>
          </>
        ) : (
          <>
            <p>{possiblyTemporaryWalletLogoutConfirmation}</p>
            <button type="button" onClick={logOut}>
              Log out
            </button>
            <button type="button" onClick={cancelLogout}>
              Cancel
            </button>
          </>
        );
      case "logging-out":
        return (
          <button type="button" disabled>
            Log out
          </button>
        );
    }
  }

  return (
    <>
      {walletSessionProgress.stage === "idle" && walletSessionProgress.failureMessage !== null && (
        <p role="alert">{walletSessionProgress.failureMessage}</p>
      )}
      {hasTemporaryWallet && <p>{temporaryWalletNotice}</p>}
      {walletSessionStage()}
    </>
  );
}
