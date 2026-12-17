import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { App } from "../App";
import type { BoardPort } from "../bindings/BoardPort";
import type { ConnectedDevice } from "../bindings/ConnectedDevice";
import type { SettingsReading } from "../bindings/SettingsReading";
import type { UnlockAttempt } from "../bindings/UnlockAttempt";

const portName = "/dev/cu.usbserial-0001";

const cp210xBoardPort: BoardPort = {
  portName,
  chipName: "CP210x",
  productName: null,
  serialNumber: null,
};

const lockedDevice: ConnectedDevice = {
  portName,
  firmwareVersion: "1.0.36",
  boardType: "M5StickCPlus2",
  deviceState: "locked",
  fixedNetwork: null,
};

const defaultSettingsReading: SettingsReading = {
  settingsDetails: {
    torEnabled: false,
    torSocksProxyAddress: "127.0.0.1:9050",
    network: "xbt-testnet4",
  },
  unreadableFile: false,
};

function mockAppCommands({
  answerConnection = () => Promise.resolve(lockedDevice),
}: {
  answerConnection?: () => Promise<ConnectedDevice>;
} = {}) {
  mockIPC((commandName) => {
    switch (commandName) {
      case "search_board_ports":
        return Promise.resolve([cp210xBoardPort]);
      case "connect_device":
        return answerConnection();
      case "read_settings":
        return Promise.resolve(defaultSettingsReading);
      case "unlock_device":
        return new Promise<UnlockAttempt>(() => undefined);
      default:
        return Promise.reject(`unexpected command ${commandName}`);
    }
  });
}

afterEach(() => {
  cleanup();
  clearMocks();
  vi.restoreAllMocks();
});

test("opens the settings over the welcome and goes back to it", () => {
  mockAppCommands();
  render(<App />);
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  expect(screen.getByRole("heading", { name: "Settings" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Connect a board" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Settings" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Back" }));
  expect(screen.getByRole("button", { name: "Connect a board" })).toBeTruthy();
  expect(screen.queryByRole("heading", { name: "Settings" })).toBeNull();
});

test("keeps the connected board after the settings, without connecting again", async () => {
  const answerConnection = vi.fn(() => Promise.resolve(lockedDevice));
  mockAppCommands({ answerConnection });
  render(<App />);
  fireEvent.click(screen.getByRole("button", { name: "Connect a board" }));
  fireEvent.click(await screen.findByRole("button", { name: `Connect ${portName}` }));
  expect(await screen.findByRole("button", { name: "Disconnect" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  expect(screen.queryByRole("button", { name: "Disconnect" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Back" }));
  expect(screen.getByRole("button", { name: "Disconnect" })).toBeTruthy();
  expect(answerConnection).toHaveBeenCalledOnce();
});

test("hides the settings button while a request waits for the board", async () => {
  mockAppCommands();
  render(<App />);
  fireEvent.click(screen.getByRole("button", { name: "Connect a board" }));
  fireEvent.click(await screen.findByRole("button", { name: `Connect ${portName}` }));
  fireEvent.click(await screen.findByRole("button", { name: "Unlock" }));
  expect(screen.queryByRole("button", { name: "Settings" })).toBeNull();
});
