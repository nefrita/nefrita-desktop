import { type SubmitEvent, useEffect, useId, useState } from "react";
import type { SettingsDetails } from "../bindings/SettingsDetails";
import type { SettingsError } from "../bindings/SettingsError";
import type { SettingsReading } from "../bindings/SettingsReading";
import { commandFailureMessage } from "../commandFailureMessage";
import { readSettings, saveSettings } from "../commands/appSettings";

type GeneralSettingsError = Exclude<SettingsError, "invalid-tor-socks-proxy-address">;

type SettingsProgress =
  | { stage: "reading" }
  | { stage: "read-failed"; failureMessage: string }
  | { stage: "editing"; settingsReading: SettingsReading };

type SaveAttempt =
  | { outcome: "saved" }
  | { outcome: "address-refused" }
  | { outcome: "failed"; failureMessage: string };

const readingText = "Reading the settings…";

const unreadableFileNotice =
  "The app could not read its settings file, so it shows the default settings. It does not talk to the PIN server until you save them.";

const addressHelpText =
  "Use 127.0.0.1:9050 for the Tor service, or 127.0.0.1:9150 for Tor Browser or arti.";

const addressRefusedMessage =
  "The address has to be an IP address and a port, such as 127.0.0.1:9050.";

const fixedNetworkText =
  "A board that is set to one network keeps it, and the app uses the network of the board.";

const settingsSavedMessage = "The settings are saved, and the app uses them from now on.";

const generalErrorMessages: Record<GeneralSettingsError, string> = {
  "settings-not-saved":
    "The app could not save its settings file, so the settings stay as they were.",
  "command-interrupted": "The app stopped before it finished with the settings.",
};

const unknownReadFailureMessage = "The settings could not be read.";

const unknownSaveFailureMessage = "The settings could not be saved.";

export function Settings({ onClose }: { onClose: () => void }) {
  const [settingsProgress, setSettingsProgress] = useState<SettingsProgress>({ stage: "reading" });

  useEffect(() => {
    let readingDiscarded = false;

    async function startSettingsReading() {
      try {
        const settingsReading = await readSettings();
        if (!readingDiscarded) {
          setSettingsProgress({ stage: "editing", settingsReading });
        }
      } catch (readFailure) {
        if (!readingDiscarded) {
          setSettingsProgress({
            stage: "read-failed",
            failureMessage: commandFailureMessage(
              readFailure,
              generalErrorMessages,
              unknownReadFailureMessage,
            ),
          });
        }
      }
    }

    startSettingsReading();
    return () => {
      readingDiscarded = true;
    };
  }, []);

  return (
    <section>
      <h2>Settings</h2>
      {settingsProgress.stage === "reading" && <p>{readingText}</p>}
      {settingsProgress.stage === "read-failed" && (
        <p role="alert">{settingsProgress.failureMessage}</p>
      )}
      {settingsProgress.stage === "editing" && (
        <SettingsForm settingsReading={settingsProgress.settingsReading} />
      )}
      <button type="button" onClick={onClose}>
        Back
      </button>
    </section>
  );
}

function SettingsForm({ settingsReading }: { settingsReading: SettingsReading }) {
  const [enteredSettings, setEnteredSettings] = useState(settingsReading.settingsDetails);
  const [unreadableFile, setUnreadableFile] = useState(settingsReading.unreadableFile);
  const [saveAttempt, setSaveAttempt] = useState<SaveAttempt | null>(null);
  const addressFieldId = useId();
  const addressHelpId = useId();
  const addressErrorId = useId();
  const addressRefused = saveAttempt?.outcome === "address-refused";

  function changeEnteredSettings(changedSettings: Partial<SettingsDetails>) {
    setEnteredSettings((currentEnteredSettings) => ({
      ...currentEnteredSettings,
      ...changedSettings,
    }));
  }

  async function saveEnteredSettings(submitEvent: SubmitEvent<HTMLFormElement>) {
    submitEvent.preventDefault();
    try {
      await saveSettings({
        ...enteredSettings,
        torSocksProxyAddress: enteredSettings.torSocksProxyAddress.trim(),
      });
      setUnreadableFile(false);
      setSaveAttempt({ outcome: "saved" });
    } catch (saveFailure) {
      if (saveFailure === "invalid-tor-socks-proxy-address") {
        setSaveAttempt({ outcome: "address-refused" });
      } else {
        setSaveAttempt({
          outcome: "failed",
          failureMessage: commandFailureMessage(
            saveFailure,
            generalErrorMessages,
            unknownSaveFailureMessage,
          ),
        });
      }
    }
  }

  return (
    <form onSubmit={saveEnteredSettings}>
      {unreadableFile && <p>{unreadableFileNotice}</p>}
      {saveAttempt?.outcome === "saved" && <p>{settingsSavedMessage}</p>}
      {saveAttempt?.outcome === "failed" && <p role="alert">{saveAttempt.failureMessage}</p>}
      <p>
        <label>
          <input
            type="checkbox"
            checked={enteredSettings.torEnabled}
            onChange={(changeEvent) =>
              changeEnteredSettings({ torEnabled: changeEvent.target.checked })
            }
          />
          Send the PIN server requests through Tor
        </label>
      </p>
      <p>
        <label htmlFor={addressFieldId}>Tor SOCKS proxy address</label>
        <input
          id={addressFieldId}
          value={enteredSettings.torSocksProxyAddress}
          onChange={(changeEvent) =>
            changeEnteredSettings({ torSocksProxyAddress: changeEvent.target.value })
          }
          aria-invalid={addressRefused}
          aria-describedby={addressRefused ? `${addressHelpId} ${addressErrorId}` : addressHelpId}
        />
        <span id={addressHelpId}>{addressHelpText}</span>
        {addressRefused && (
          <span id={addressErrorId} role="alert">
            {addressRefusedMessage}
          </span>
        )}
      </p>
      <fieldset>
        <legend>Network</legend>
        <label>
          <input
            type="radio"
            name="network"
            checked={enteredSettings.network === "xbt"}
            onChange={() => changeEnteredSettings({ network: "xbt" })}
          />
          XBT
        </label>
        <label>
          <input
            type="radio"
            name="network"
            checked={enteredSettings.network === "xbt-testnet4"}
            onChange={() => changeEnteredSettings({ network: "xbt-testnet4" })}
          />
          XBT testnet4
        </label>
        <p>{fixedNetworkText}</p>
      </fieldset>
      <button type="submit">Save</button>
    </form>
  );
}
