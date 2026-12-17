import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { SettingsDetails } from "../../bindings/SettingsDetails";
import type { SettingsError } from "../../bindings/SettingsError";
import type { SettingsReading } from "../../bindings/SettingsReading";
import { Settings } from "../Settings";

type SaveSettingsArguments = { settingsDetails: SettingsDetails };

const torEnabledLabel = "Send the PIN server requests through Tor";

const addressLabel = "Tor SOCKS proxy address";

const unreadableFileNotice =
  "The app could not read its settings file, so it shows the default settings. It does not talk to the PIN server until you save them.";

const addressRefusedMessage =
  "The address has to be an IP address and a port, such as 127.0.0.1:9050.";

const settingsSavedMessage = "The settings are saved, and the app uses them from now on.";

const defaultSettingsReading: SettingsReading = {
  settingsDetails: {
    torEnabled: false,
    torSocksProxyAddress: "127.0.0.1:9050",
    network: "xbt-testnet4",
  },
  unreadableFile: false,
};

const torBrowserSettingsReading: SettingsReading = {
  settingsDetails: {
    torEnabled: true,
    torSocksProxyAddress: "127.0.0.1:9150",
    network: "xbt",
  },
  unreadableFile: false,
};

const messagesByGeneralError: [SettingsError, string][] = [
  [
    "settings-not-saved",
    "The app could not save its settings file, so the settings stay as they were.",
  ],
  ["command-interrupted", "The app stopped before it finished with the settings."],
];

function mockSettingsCommands({
  answerReading = () => Promise.resolve(defaultSettingsReading),
  answerSaving = () => Promise.resolve(),
}: {
  answerReading?: () => Promise<SettingsReading>;
  answerSaving?: (settingsDetails: SettingsDetails) => Promise<void>;
} = {}) {
  mockIPC((commandName, commandArguments) => {
    switch (commandName) {
      case "read_settings":
        return answerReading();
      case "save_settings":
        return answerSaving((commandArguments as SaveSettingsArguments).settingsDetails);
      default:
        return Promise.reject(`unexpected command ${commandName}`);
    }
  });
}

function renderSettings({ onClose = () => undefined }: { onClose?: () => void } = {}) {
  render(<Settings onClose={onClose} />);
}

async function pressSave() {
  fireEvent.click(await screen.findByRole("button", { name: "Save" }));
}

afterEach(() => {
  cleanup();
  clearMocks();
  vi.restoreAllMocks();
});

test("says that it reads the settings until they arrive, and then shows them", async () => {
  let finishReading: (settingsReading: SettingsReading) => void = () => undefined;
  mockSettingsCommands({
    answerReading: () =>
      new Promise<SettingsReading>((resolveReading) => {
        finishReading = resolveReading;
      }),
  });
  renderSettings();
  expect(screen.getByText("Reading the settings…")).toBeTruthy();
  finishReading(torBrowserSettingsReading);
  await screen.findByRole("button", { name: "Save" });
  expect(screen.getByRole("checkbox", { name: torEnabledLabel, checked: true })).toBeTruthy();
  expect(screen.getByLabelText<HTMLInputElement>(addressLabel).value).toBe("127.0.0.1:9150");
  expect(screen.getByRole("radio", { name: "XBT", checked: true })).toBeTruthy();
  expect(screen.queryByText("Reading the settings…")).toBeNull();
});

test("explains a failed reading and offers only to go back", async () => {
  mockSettingsCommands({ answerReading: () => Promise.reject("command-interrupted") });
  renderSettings();
  const failureParagraph = await screen.findByRole("alert");
  expect(failureParagraph.textContent).toBe(
    "The app stopped before it finished with the settings.",
  );
  expect(screen.getByRole("button", { name: "Back" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
});

test("shows a general message and logs the cause for an unknown read failure", async () => {
  const consoleErrorSpy = vi.spyOn(console, "error").mockImplementation(() => undefined);
  mockSettingsCommands({
    answerReading: () => Promise.reject("Command read_settings not allowed by ACL"),
  });
  renderSettings();
  const failureParagraph = await screen.findByRole("alert");
  expect(failureParagraph.textContent).toBe("The settings could not be read.");
  expect(consoleErrorSpy).toHaveBeenCalledWith(
    "The settings could not be read.",
    "Command read_settings not allowed by ACL",
  );
});

test("saves the entered settings with the address trimmed and says so", async () => {
  const answerSaving = vi.fn(() => Promise.resolve());
  mockSettingsCommands({ answerSaving });
  renderSettings();
  fireEvent.click(await screen.findByRole("checkbox", { name: torEnabledLabel }));
  fireEvent.change(screen.getByLabelText(addressLabel), { target: { value: " 127.0.0.1:9150 " } });
  fireEvent.click(screen.getByRole("radio", { name: "XBT" }));
  await pressSave();
  expect(await screen.findByText(settingsSavedMessage)).toBeTruthy();
  expect(answerSaving).toHaveBeenCalledWith({
    torEnabled: true,
    torSocksProxyAddress: "127.0.0.1:9150",
    network: "xbt",
  });
});

test("marks the address and explains it when the app refuses it", async () => {
  mockSettingsCommands({ answerSaving: () => Promise.reject("invalid-tor-socks-proxy-address") });
  renderSettings();
  await pressSave();
  const addressFailureSpan = await screen.findByRole("alert");
  const addressField = screen.getByLabelText(addressLabel);
  expect(addressFailureSpan.textContent).toBe(addressRefusedMessage);
  expect(addressField.getAttribute("aria-invalid")).toBe("true");
  expect(addressField.getAttribute("aria-describedby")?.split(" ")).toContain(
    addressFailureSpan.id,
  );
});

test.each(messagesByGeneralError)(
  "explains the %s failure and offers to save again",
  async (generalError, expectedMessage) => {
    mockSettingsCommands({ answerSaving: () => Promise.reject(generalError) });
    renderSettings();
    await pressSave();
    const failureParagraph = await screen.findByRole("alert");
    expect(failureParagraph.textContent).toBe(expectedMessage);
    expect(screen.getByRole("button", { name: "Save" })).toBeTruthy();
  },
);

test("shows a general message and logs the cause for an unknown save failure", async () => {
  const consoleErrorSpy = vi.spyOn(console, "error").mockImplementation(() => undefined);
  mockSettingsCommands({
    answerSaving: () => Promise.reject("Command save_settings not allowed by ACL"),
  });
  renderSettings();
  await pressSave();
  const failureParagraph = await screen.findByRole("alert");
  expect(failureParagraph.textContent).toBe("The settings could not be saved.");
  expect(consoleErrorSpy).toHaveBeenCalledWith(
    "The settings could not be saved.",
    "Command save_settings not allowed by ACL",
  );
});

test("warns about the unreadable settings file until the settings are saved", async () => {
  mockSettingsCommands({
    answerReading: () => Promise.resolve({ ...defaultSettingsReading, unreadableFile: true }),
  });
  renderSettings();
  expect(await screen.findByText(unreadableFileNotice)).toBeTruthy();
  await pressSave();
  expect(await screen.findByText(settingsSavedMessage)).toBeTruthy();
  expect(screen.queryByText(unreadableFileNotice)).toBeNull();
});

test("goes back without saving", async () => {
  const answerSaving = vi.fn(() => Promise.resolve());
  const onClose = vi.fn();
  mockSettingsCommands({ answerSaving });
  renderSettings({ onClose });
  await screen.findByRole("button", { name: "Save" });
  fireEvent.click(screen.getByRole("button", { name: "Back" }));
  expect(onClose).toHaveBeenCalledOnce();
  expect(answerSaving).not.toHaveBeenCalled();
});
