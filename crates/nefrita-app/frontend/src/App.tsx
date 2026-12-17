import { useState } from "react";
import { DeviceConnection } from "./DeviceConnection";
import { Settings } from "./Settings";
import { Welcome } from "./Welcome";

type AppView = "welcome" | "device-connection";

export function App() {
  const [currentView, setCurrentView] = useState<AppView>("welcome");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [boardWaiting, setBoardWaiting] = useState(false);

  return (
    <main>
      <header>
        <h1>Nefrita</h1>
        {!settingsOpen && !boardWaiting && (
          <button type="button" onClick={() => setSettingsOpen(true)}>
            Settings
          </button>
        )}
      </header>
      {settingsOpen && <Settings onClose={() => setSettingsOpen(false)} />}
      <div hidden={settingsOpen}>
        {currentView === "welcome" ? (
          <Welcome onConnectDevice={() => setCurrentView("device-connection")} />
        ) : (
          <DeviceConnection onBoardWaitingChange={setBoardWaiting} />
        )}
      </div>
    </main>
  );
}
