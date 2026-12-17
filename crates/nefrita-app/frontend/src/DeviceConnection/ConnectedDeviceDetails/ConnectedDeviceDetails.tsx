import { useEffect, useState } from "react";
import type { ConnectedDevice } from "../../bindings/ConnectedDevice";
import type { ConnectedDeviceState } from "../../bindings/ConnectedDeviceState";
import type { SettingsNetwork } from "../../bindings/SettingsNetwork";
import { searchBoardPorts } from "../../commands/boardPorts";
import { DeviceUnlock } from "../DeviceUnlock";
import { WalletSetup } from "../WalletSetup";

export const portCheckIntervalMilliseconds = 2000;

const deviceStateLabels: Record<ConnectedDeviceState, string> = {
  uninitialized: "No wallet yet",
  unsaved: "Wallet not saved",
  locked: "Locked",
  ready: "Unlocked",
  temporary: "Temporary wallet",
  "temporary-unlocked": "Temporary wallet, unlocked",
  "unlocked-possibly-temporary": "Unlocked",
};

const fixedNetworkLabels: Record<SettingsNetwork, string> = {
  xbt: "XBT, set by the board",
  "xbt-testnet4": "XBT testnet4, set by the board",
};

export function ConnectedDeviceDetails({
  connectedDevice,
  onDisconnect,
  onUnplugged,
  onDeviceStateChange,
  onBoardWaitingChange,
}: {
  connectedDevice: ConnectedDevice;
  onDisconnect: () => void;
  onUnplugged: () => void;
  onDeviceStateChange: (deviceState: ConnectedDeviceState) => void;
  onBoardWaitingChange: (boardWaiting: boolean) => void;
}) {
  const [boardWaiting, setBoardWaiting] = useState(false);
  const [sectionChangeMessage, setSectionChangeMessage] = useState<string | null>(null);
  const withoutASavedWallet =
    connectedDevice.deviceState === "uninitialized" || connectedDevice.deviceState === "unsaved";

  useEffect(() => {
    let portChecksStopped = false;
    const portCheckTimer = setInterval(async () => {
      try {
        const boardPorts = await searchBoardPorts();
        const portStillListed = boardPorts.some(
          (boardPort) => boardPort.portName === connectedDevice.portName,
        );
        if (!portChecksStopped && !portStillListed) {
          stopPortChecks();
          onUnplugged();
        }
      } catch (searchFailure) {
        console.error("The check of the connected board failed:", searchFailure);
      }
    }, portCheckIntervalMilliseconds);

    function stopPortChecks() {
      portChecksStopped = true;
      clearInterval(portCheckTimer);
    }

    return stopPortChecks;
  }, [connectedDevice.portName, onUnplugged]);

  useEffect(() => {
    return () => onBoardWaitingChange(false);
  }, [onBoardWaitingChange]);

  function changeDeviceState(deviceState: ConnectedDeviceState, newSectionChangeMessage?: string) {
    setSectionChangeMessage(newSectionChangeMessage ?? null);
    onDeviceStateChange(deviceState);
  }

  function changeBoardWaiting(boardWaitingNow: boolean) {
    if (boardWaitingNow) {
      setSectionChangeMessage(null);
    }
    setBoardWaiting(boardWaitingNow);
    onBoardWaitingChange(boardWaitingNow);
  }

  return (
    <section>
      <h2>Connected board</h2>
      <dl>
        <dt>Port</dt>
        <dd>{connectedDevice.portName}</dd>
        <dt>Firmware</dt>
        <dd>{connectedDevice.firmwareVersion}</dd>
        <dt>Board</dt>
        <dd>{connectedDevice.boardType}</dd>
        <dt>State</dt>
        <dd>{deviceStateLabels[connectedDevice.deviceState]}</dd>
        {connectedDevice.fixedNetwork !== null && (
          <>
            <dt>Network</dt>
            <dd>{fixedNetworkLabels[connectedDevice.fixedNetwork]}</dd>
          </>
        )}
      </dl>
      {sectionChangeMessage !== null && <p>{sectionChangeMessage}</p>}
      {withoutASavedWallet ? (
        <WalletSetup
          deviceState={connectedDevice.deviceState}
          onDeviceStateChange={changeDeviceState}
          onBoardWaitingChange={changeBoardWaiting}
        />
      ) : (
        <DeviceUnlock
          deviceState={connectedDevice.deviceState}
          onDeviceStateChange={changeDeviceState}
          onUnlockingChange={changeBoardWaiting}
        />
      )}
      {!boardWaiting && (
        <button type="button" onClick={onDisconnect}>
          Disconnect
        </button>
      )}
    </section>
  );
}
