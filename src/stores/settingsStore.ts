import { create } from "zustand";
import { loadSettings, saveSettings } from "../lib/api";
import { toAppError } from "../lib/errors";
import type { AppError, Settings } from "../lib/types";

interface SettingsState {
  settings: Settings;
  error: AppError | null;
  load: () => Promise<void>;
  update: (change: Partial<Settings>) => Promise<void>;
}

const DEFAULTS: Settings = {
  codec: "h265",
  preset: "balanced",
  speed: "normal",
  outputFolder: null,
};

export const useSettingsStore = create<SettingsState>()((set, get) => ({
  settings: DEFAULTS,
  error: null,

  load: async () => {
    try {
      set({ settings: await loadSettings() });
    } catch (error) {
      set({ error: toAppError(error) });
    }
  },

  update: async (change) => {
    const settings = { ...get().settings, ...change };
    set({ settings, error: null });
    try {
      await saveSettings(settings);
    } catch (error) {
      set({ error: toAppError(error) });
    }
  },
}));
