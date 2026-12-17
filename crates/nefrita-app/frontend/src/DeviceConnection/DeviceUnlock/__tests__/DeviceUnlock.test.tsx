import type { Channel } from "@tauri-apps/api/core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { ConnectedDeviceState } from "../../../bindings/ConnectedDeviceState";
import type { DeviceUnlockError } from "../../../bindings/DeviceUnlockError";
import type { UnlockAttempt } from "../../../bindings/UnlockAttempt";
import type { UnlockStep } from "../../../bindings/UnlockStep";
import { DeviceUnlock } from "../DeviceUnlock";

type UnlockDeviceArguments = { unlockStepChannel: Channel<UnlockStep> };

const temporaryWalletNotice =
  "This wallet is temporary: the board erases its recovery phrase when it is powered off or when you log out.";

const eraseConfirmation =
  "Logging out erases this temporary wallet. To use it again, you have to enter its recovery phrase on the board.";

const possiblyTemporaryWalletLogoutConfirmation =
  "If this wallet is temporary, logging out erases it. To use it again, you have to enter its recovery phrase on the board.";

const pinRefusedMessage =
  "The board refused the PIN. It shows how many attempts are left when you unlock it again.";

const walletErasedMessage = "The board refused the PIN three times in a row and erased its wallet.";

const unlockedSavedWallet: UnlockAttempt = { outcome: "unlocked", deviceState: "ready" };

const unlockedTemporaryWallet: UnlockAttempt = {
  outcome: "unlocked",
  deviceState: "temporary-unlocked",
};

const refusedPinOnALockedWallet: UnlockAttempt = { outcome: "refused", deviceState: "locked" };

const refusedPinThatErasedTheWallet: UnlockAttempt = {
  outcome: "refused",
  deviceState: "uninitialized",
};

const messagesByUnlockError: [DeviceUnlockError, string][] = [
  [
    "settings-unreadable",
    "The app could not read its settings file. Open Settings, check the settings and save them.",
  ],
  ["no-connected-device", "The app is no longer connected to the board. Connect it again."],
  ["connection-lost", "The connection to the board was lost. Check the cable and try again."],
  [
    "device-not-answering",
    "The board did not answer in time. If it shows a menu or a message, go back to its main screen and try again.",
  ],
  ["pin-entry-cancelled", "The PIN entry was cancelled on the board."],
  [
    "network-mismatch",
    "The board is set to another network than the one the app used. Connect the board again and retry.",
  ],
  ["temporary-wallet-in-use", "The temporary wallet of the board is in use by another connection."],
  [
    "pin-server-exchange-failed",
    "The exchange with the PIN server failed. Check that the server is running and try again.",
  ],
  [
    "pin-server-needs-tor",
    "The PIN server of the board can only be reached through Tor. Turn on Tor in Settings.",
  ],
  [
    "pin-server-without-onion-url",
    "Tor is on, and the PIN server of the board has no onion URL. Turn off Tor in Settings, or give the board a PIN server with an onion URL.",
  ],
  [
    "tor-proxy-unreachable",
    "Tor does not answer at the address in Settings. Start Tor, or check its address in Settings.",
  ],
  ["pin-server-misconfigured", "The PIN server set on the board is not valid."],
  [
    "unsupported-pin-server-request",
    "The board asked for a PIN server request that the app does not support.",
  ],
  ["device-rejected-request", "The board could not complete the request."],
  [
    "device-not-recognized",
    "The board did not answer like a Nefrita board. Check that it runs the Nefrita firmware.",
  ],
  ["command-interrupted", "The app stopped before it finished talking to the board."],
];

function mockUnlockCommands({
  answerUnlock = () => Promise.resolve(unlockedSavedWallet),
  answerLogout = () => Promise.resolve<ConnectedDeviceState>("locked"),
}: {
  answerUnlock?: (unlockStepChannel: Channel<UnlockStep>) => Promise<UnlockAttempt>;
  answerLogout?: () => Promise<ConnectedDeviceState>;
} = {}) {
  mockIPC((commandName, commandArguments) => {
    switch (commandName) {
      case "unlock_device":
        return answerUnlock((commandArguments as UnlockDeviceArguments).unlockStepChannel);
      case "logout_device":
        return answerLogout();
      default:
        return Promise.reject(`unexpected command ${commandName}`);
    }
  });
}

function renderDeviceUnlock({
  deviceState = "locked",
  onDeviceStateChange = () => undefined,
  onUnlockingChange = () => undefined,
}: {
  deviceState?: ConnectedDeviceState;
  onDeviceStateChange?: (deviceState: ConnectedDeviceState, sectionChangeMessage?: string) => void;
  onUnlockingChange?: (unlockInProgress: boolean) => void;
} = {}) {
  render(
    <DeviceUnlock
      deviceState={deviceState}
      onDeviceStateChange={onDeviceStateChange}
      onUnlockingChange={onUnlockingChange}
    />,
  );
}

function pressUnlock() {
  fireEvent.click(screen.getByRole("button", { name: "Unlock" }));
}

function pressLogOut() {
  fireEvent.click(screen.getByRole("button", { name: "Log out" }));
}

afterEach(() => {
  cleanup();
  clearMocks();
  vi.restoreAllMocks();
});

test("asks for the PIN, shows each unlock step and reports the new state", async () => {
  let reportUnlockStep: (unlockStep: UnlockStep) => void = () => undefined;
  let finishUnlock: (unlockAttempt: UnlockAttempt) => void = () => undefined;
  mockUnlockCommands({
    answerUnlock: (unlockStepChannel) => {
      reportUnlockStep = unlockStepChannel.onmessage;
      return new Promise<UnlockAttempt>((resolveUnlock) => {
        finishUnlock = resolveUnlock;
      });
    },
  });
  const onDeviceStateChange = vi.fn();
  const onUnlockingChange = vi.fn();
  renderDeviceUnlock({ onDeviceStateChange, onUnlockingChange });
  pressUnlock();
  expect(await screen.findByText("Enter your PIN on the board.")).toBeTruthy();
  act(() => reportUnlockStep("pin-server-exchange"));
  expect(screen.getByText("Contacting the PIN server…")).toBeTruthy();
  act(() => reportUnlockStep("pin-server-reply-check"));
  expect(screen.getByText("The board is checking the answer of the PIN server…")).toBeTruthy();
  finishUnlock(unlockedSavedWallet);
  await waitFor(() => expect(onDeviceStateChange).toHaveBeenCalledWith("ready"));
  expect(onUnlockingChange.mock.calls).toEqual([[true], [false]]);
});

test("explains a refused PIN that leaves the board locked", async () => {
  const onDeviceStateChange = vi.fn();
  mockUnlockCommands({ answerUnlock: () => Promise.resolve(refusedPinOnALockedWallet) });
  renderDeviceUnlock({ onDeviceStateChange });
  pressUnlock();
  const failureParagraph = await screen.findByRole("alert");
  expect(failureParagraph.textContent).toBe(pinRefusedMessage);
  expect(onDeviceStateChange).toHaveBeenCalledWith("locked");
});

test("reports the new state with the erased wallet instead of explaining it here", async () => {
  const onDeviceStateChange = vi.fn();
  mockUnlockCommands({ answerUnlock: () => Promise.resolve(refusedPinThatErasedTheWallet) });
  renderDeviceUnlock({ onDeviceStateChange });
  pressUnlock();
  await waitFor(() =>
    expect(onDeviceStateChange).toHaveBeenCalledWith("uninitialized", walletErasedMessage),
  );
  expect(screen.queryByRole("alert")).toBeNull();
});

test("asks to press continue while the board shows the refused PIN", async () => {
  let reportUnlockStep: (unlockStep: UnlockStep) => void = () => undefined;
  let finishUnlock: (unlockAttempt: UnlockAttempt) => void = () => undefined;
  mockUnlockCommands({
    answerUnlock: (unlockStepChannel) => {
      reportUnlockStep = unlockStepChannel.onmessage;
      return new Promise<UnlockAttempt>((resolveUnlock) => {
        finishUnlock = resolveUnlock;
      });
    },
  });
  renderDeviceUnlock();
  pressUnlock();
  await screen.findByText("Enter your PIN on the board.");
  act(() => reportUnlockStep("refused-pin"));
  expect(screen.getByText("The board refused the PIN. Press continue on the board.")).toBeTruthy();
  finishUnlock(refusedPinOnALockedWallet);
  const failureParagraph = await screen.findByRole("alert");
  expect(failureParagraph.textContent).toBe(pinRefusedMessage);
});

test.each(messagesByUnlockError)(
  "explains the %s failure and offers to unlock again",
  async (unlockError, expectedMessage) => {
    mockUnlockCommands({ answerUnlock: () => Promise.reject(unlockError) });
    renderDeviceUnlock();
    pressUnlock();
    const failureParagraph = await screen.findByRole("alert");
    expect(failureParagraph.textContent).toBe(expectedMessage);
    expect(screen.getByRole("button", { name: "Unlock" })).toBeTruthy();
  },
);

test("shows a general message and logs the cause for an unknown unlock failure", async () => {
  const consoleErrorSpy = vi.spyOn(console, "error").mockImplementation(() => undefined);
  mockUnlockCommands({
    answerUnlock: () => Promise.reject("Command unlock_device not allowed by ACL"),
  });
  renderDeviceUnlock();
  pressUnlock();
  const failureParagraph = await screen.findByRole("alert");
  expect(failureParagraph.textContent).toBe("The board could not be unlocked.");
  expect(consoleErrorSpy).toHaveBeenCalledWith(
    "The board could not be unlocked.",
    "Command unlock_device not allowed by ACL",
  );
});

test("unlocks a temporary wallet without asking for the PIN", async () => {
  const onDeviceStateChange = vi.fn();
  mockUnlockCommands({ answerUnlock: () => Promise.resolve(unlockedTemporaryWallet) });
  renderDeviceUnlock({ deviceState: "temporary", onDeviceStateChange });
  expect(screen.getByText(temporaryWalletNotice)).toBeTruthy();
  pressUnlock();
  expect(screen.getByText("Unlocking…")).toBeTruthy();
  await waitFor(() => expect(onDeviceStateChange).toHaveBeenCalledWith("temporary-unlocked"));
});

test("erases an unlocked temporary wallet only after the erase is confirmed", async () => {
  const answerLogout = vi.fn(() => Promise.resolve<ConnectedDeviceState>("uninitialized"));
  mockUnlockCommands({ answerLogout });
  const onDeviceStateChange = vi.fn();
  renderDeviceUnlock({ deviceState: "temporary-unlocked", onDeviceStateChange });
  expect(screen.getByText(temporaryWalletNotice)).toBeTruthy();
  pressLogOut();
  expect(screen.getByText(eraseConfirmation)).toBeTruthy();
  expect(answerLogout).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Erase the wallet" }));
  await waitFor(() => expect(onDeviceStateChange).toHaveBeenCalledWith("uninitialized"));
  expect(answerLogout).toHaveBeenCalledOnce();
});

test("keeps the unlocked temporary wallet when the erase is not confirmed", () => {
  const answerLogout = vi.fn(() => Promise.resolve<ConnectedDeviceState>("uninitialized"));
  mockUnlockCommands({ answerLogout });
  renderDeviceUnlock({ deviceState: "temporary-unlocked" });
  pressLogOut();
  fireEvent.click(screen.getByRole("button", { name: "Keep the wallet" }));
  expect(screen.getByRole("button", { name: "Log out" })).toBeTruthy();
  expect(screen.queryByText(eraseConfirmation)).toBeNull();
  expect(answerLogout).not.toHaveBeenCalled();
});

test("logs out a wallet that may be temporary once the logout is confirmed", async () => {
  const onDeviceStateChange = vi.fn();
  mockUnlockCommands();
  renderDeviceUnlock({ deviceState: "unlocked-possibly-temporary", onDeviceStateChange });
  pressLogOut();
  expect(screen.getByText(possiblyTemporaryWalletLogoutConfirmation)).toBeTruthy();
  pressLogOut();
  await waitFor(() => expect(onDeviceStateChange).toHaveBeenCalledWith("locked"));
});

test("keeps a wallet that may be temporary when the logout is cancelled", () => {
  const answerLogout = vi.fn(() => Promise.resolve<ConnectedDeviceState>("locked"));
  mockUnlockCommands({ answerLogout });
  renderDeviceUnlock({ deviceState: "unlocked-possibly-temporary" });
  pressLogOut();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.getByRole("button", { name: "Log out" })).toBeTruthy();
  expect(screen.queryByText(possiblyTemporaryWalletLogoutConfirmation)).toBeNull();
  expect(answerLogout).not.toHaveBeenCalled();
});

test("locks an unlocked saved wallet without asking to confirm", async () => {
  const onDeviceStateChange = vi.fn();
  mockUnlockCommands();
  renderDeviceUnlock({ deviceState: "ready", onDeviceStateChange });
  pressLogOut();
  await waitFor(() => expect(onDeviceStateChange).toHaveBeenCalledWith("locked"));
  expect(screen.queryByText(eraseConfirmation)).toBeNull();
  expect(screen.queryByText(possiblyTemporaryWalletLogoutConfirmation)).toBeNull();
});

test("shows a general message and logs the cause for an unknown logout failure", async () => {
  const consoleErrorSpy = vi.spyOn(console, "error").mockImplementation(() => undefined);
  mockUnlockCommands({
    answerLogout: () => Promise.reject("Command logout_device not allowed by ACL"),
  });
  renderDeviceUnlock({ deviceState: "ready" });
  pressLogOut();
  const failureParagraph = await screen.findByRole("alert");
  expect(failureParagraph.textContent).toBe("The board could not be logged out.");
  expect(consoleErrorSpy).toHaveBeenCalledWith(
    "The board could not be logged out.",
    "Command logout_device not allowed by ACL",
  );
});
