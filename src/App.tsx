import { useEffect, useState, useRef, type ReactNode } from "react";
import { toast, Toaster } from "sonner";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { platform } from "@tauri-apps/plugin-os";
import {
  checkAccessibilityPermission,
  checkMicrophonePermission,
} from "tauri-plugin-macos-permissions-api";
import {
  ModelStateEvent,
  RecordingErrorEvent,
  TranscriptionErrorEvent,
} from "./lib/types/events";
import "./App.css";
import AccessibilityPermissions from "./components/AccessibilityPermissions";
import SecureInputWarning from "./components/SecureInputWarning";
import Onboarding, {
  AccessibilityOnboarding,
  BanglaOnboarding,
  type BanglaChoice,
} from "./components/onboarding";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { Sidebar, SidebarSection, SECTIONS_CONFIG } from "./components/Sidebar";
import { AboutSettings, ModelsSettings } from "./components/settings";
import { WhatsNewGate } from "./components/whats-new";
import { useSettings } from "./hooks/useSettings";
import { useAutoSelectDownloadedModel } from "./hooks/useAutoSelectDownloadedModel";
import { useSettingsStore } from "./stores/settingsStore";
import { commands, MAX_ENGLISH_MINUTES } from "@/bindings";

type OnboardingStep = "accessibility" | "model" | "bangla" | "done";

const renderSettingsContent = (
  section: SidebarSection,
  banglaRequests: number,
  showCredits: boolean,
  onShowCredits: () => void,
) => {
  if (section === "models") {
    // A new key opens the section again when the page is already showing.
    return (
      <ModelsSettings
        key={banglaRequests}
        banglaOpen={banglaRequests > 0}
        onShowCredits={onShowCredits}
      />
    );
  }
  if (section === "about") {
    return <AboutSettings showCredits={showCredits} />;
  }
  const ActiveComponent =
    SECTIONS_CONFIG[section]?.component || SECTIONS_CONFIG.general.component;
  return <ActiveComponent />;
};

function App() {
  const { t } = useTranslation();
  const [onboardingStep, setOnboardingStep] = useState<OnboardingStep | null>(
    null,
  );
  // Track if this is a returning user who just needs to grant permissions
  // (vs a new user who needs full onboarding including model selection)
  const [isReturningUser, setIsReturningUser] = useState(false);
  const [currentSection, setCurrentSection] =
    useState<SidebarSection>("general");
  // How often the menu bar has asked for the Bangla setup since the user last
  // chose a page. Above zero, Models opens with বাংলা expanded.
  const [banglaRequests, setBanglaRequests] = useState(0);
  // About was opened from "Model credits", so it starts at the credits.
  const [showCredits, setShowCredits] = useState(false);
  const { settings, updateSetting } = useSettings();
  const refreshAudioDevices = useSettingsStore(
    (state) => state.refreshAudioDevices,
  );
  const refreshOutputDevices = useSettingsStore(
    (state) => state.refreshOutputDevices,
  );
  const hasCompletedPostOnboardingInit = useRef(false);
  useAutoSelectDownloadedModel(onboardingStep === "done");

  useEffect(() => {
    checkOnboardingStatus();
  }, []);

  // Initialize Enigo, shortcuts, and refresh audio devices when main app loads
  useEffect(() => {
    if (onboardingStep === "done" && !hasCompletedPostOnboardingInit.current) {
      hasCompletedPostOnboardingInit.current = true;
      Promise.all([
        commands.initializeEnigo(),
        commands.initializeShortcuts(),
      ]).catch((e) => {
        console.warn("Failed to initialize:", e);
      });
      refreshAudioDevices();
      refreshOutputDevices();
    }
  }, [onboardingStep, refreshAudioDevices, refreshOutputDevices]);

  // Handle keyboard shortcuts for debug mode toggle
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      // Check for Ctrl+Shift+D (Windows/Linux) or Cmd+Shift+D (macOS)
      const isDebugShortcut =
        event.shiftKey &&
        event.key.toLowerCase() === "d" &&
        (event.ctrlKey || event.metaKey);

      if (isDebugShortcut) {
        event.preventDefault();
        const currentDebugMode = settings?.debug_mode ?? false;
        updateSetting("debug_mode", !currentDebugMode);
      }
    };

    // Add event listener when component mounts
    document.addEventListener("keydown", handleKeyDown);

    // Cleanup event listener when component unmounts
    return () => {
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [settings?.debug_mode, updateSetting]);

  // Listen for recording errors from the backend and show a toast
  useEffect(() => {
    const unlisten = listen<RecordingErrorEvent>("recording-error", (event) => {
      const { error_type, detail } = event.payload;

      if (error_type === "microphone_permission_denied") {
        const currentPlatform = platform();
        const platformKey = `errors.micPermissionDenied.${currentPlatform}`;
        const description = t(platformKey, {
          defaultValue: t("errors.micPermissionDenied.generic"),
        });
        toast.error(t("errors.micPermissionDeniedTitle"), { description });
      } else if (error_type === "no_input_device") {
        toast.error(t("errors.noInputDeviceTitle"), {
          description: t("errors.noInputDevice"),
        });
      } else {
        toast.error(
          t("errors.recordingFailed", { error: detail ?? "Unknown error" }),
        );
      }
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [t]);

  // The tray's "Bangla setup needs attention" item sends "bangla". That setup
  // lives inside the Models page.
  useEffect(() => {
    const unlisten = listen<string>("open-settings-section", (event) => {
      if (event.payload === "bangla") {
        setCurrentSection("models");
        setBanglaRequests((count) => count + 1);
      } else if (event.payload in SECTIONS_CONFIG) {
        setCurrentSection(event.payload as SidebarSection);
      }
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  // Reaching the time limit finishes the recording normally; this is
  // informational, not a failure. The events carry no user content.
  useEffect(() => {
    const listeners = (["bangla", "english"] as const).map((language) =>
      listen(`${language}-recording-limit-reached`, () => {
        toast.info(
          t(`${language}.recordingLimit.title`, {
            minutes: MAX_ENGLISH_MINUTES,
          }),
          { description: t(`${language}.recordingLimit.description`) },
        );
      }),
    );
    return () => {
      listeners.forEach((unlisten) => unlisten.then((fn) => fn()));
    };
  }, [t]);

  // Cloud STT failures use stable error codes rather than raw provider errors:
  // transport details can include private endpoint configuration or content.
  // English sends these only when it runs online.
  useEffect(() => {
    const showError = (
      language: "bangla" | "english",
      { error_type, provider, percentage }: TranscriptionErrorEvent,
    ) => {
      const notReady = [
        "not_set_up",
        "local_model_missing",
        "local_model_downloading",
      ].includes(error_type);
      const show = notReady ? toast.info : toast.error;
      const service = t(`bangla.provider.${provider}`, {
        defaultValue: provider,
      });
      show(t(`${language}.errors.${notReady ? "notReadyTitle" : "title"}`), {
        description: t(`${language}.errors.${error_type}`, {
          percentage,
          minutes: MAX_ENGLISH_MINUTES,
          context: provider,
          service,
          defaultValue: t(`${language}.errors.provider`, { service }),
        }),
      });
    };
    const listeners = (["bangla", "english"] as const).map((language) =>
      listen<TranscriptionErrorEvent>(
        `${language}-transcription-error`,
        (event) => showError(language, event.payload),
      ),
    );
    return () => {
      listeners.forEach((unlisten) => unlisten.then((fn) => fn()));
    };
  }, [t]);

  // Romanization errors are likewise content-free. A verified raw Bangla
  // transcript may still be pasted by the backend as the explicit fallback.
  useEffect(() => {
    const unlisten = listen<{ error_type: string }>(
      "bangla-romanization-error",
      (event) => {
        toast.error(t("bangla.romanization.errors.title"), {
          description: t(
            `bangla.romanization.errors.${event.payload.error_type}`,
            { defaultValue: t("bangla.romanization.errors.provider") },
          ),
        });
      },
    );
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [t]);

  // Listen for paste failures and show a toast.
  // The technical error detail is logged to kotha.log on the Rust side
  // (see actions.rs `error!("Failed to paste transcription: ...")`),
  // so we show a localized, user-friendly message here instead of the raw error.
  useEffect(() => {
    const unlisten = listen("paste-error", () => {
      toast.error(t("errors.pasteFailedTitle"), {
        description: t("errors.pasteFailed"),
      });
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [t]);

  // Listen for transcription failures and show a toast.
  // The payload is the backend error message (also logged to kotha.log).
  useEffect(() => {
    const unlisten = listen<string>("transcription-error", (event) => {
      toast.error(t("errors.transcriptionFailedTitle"), {
        description: event.payload,
      });
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [t]);

  // Listen for model loading failures and show a toast
  useEffect(() => {
    const unlisten = listen<ModelStateEvent>("model-state-changed", (event) => {
      if (event.payload.event_type === "loading_failed") {
        toast.error(
          t("errors.modelLoadFailed", {
            model:
              event.payload.model_name || t("errors.modelLoadFailedUnknown"),
          }),
          {
            description: event.payload.error,
          },
        );
      }
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [t]);

  const revealMainWindowForPermissions = async () => {
    try {
      await commands.showMainWindowCommand();
    } catch (e) {
      console.warn("Failed to show main window for permission onboarding:", e);
    }
  };

  const checkOnboardingStatus = async () => {
    try {
      const settingsResult = await commands.getAppSettings();
      const hasCompletedOnboarding =
        settingsResult.status === "ok" &&
        settingsResult.data.onboarding_completed === true;
      const currentPlatform = platform();

      if (hasCompletedOnboarding) {
        // Returning user - check if they need to grant permissions first
        setIsReturningUser(true);

        if (currentPlatform === "macos") {
          try {
            const [hasAccessibility, hasMicrophone] = await Promise.all([
              checkAccessibilityPermission(),
              checkMicrophonePermission(),
            ]);
            if (!hasAccessibility || !hasMicrophone) {
              await revealMainWindowForPermissions();
              setOnboardingStep("accessibility");
              return;
            }
          } catch (e) {
            console.warn("Failed to check macOS permissions:", e);
            // If we can't check, proceed to main app and let them fix it there
          }
        }

        if (currentPlatform === "windows") {
          try {
            const microphoneStatus =
              await commands.getWindowsMicrophonePermissionStatus();
            if (
              microphoneStatus.supported &&
              microphoneStatus.overall_access === "denied"
            ) {
              await revealMainWindowForPermissions();
              setOnboardingStep("accessibility");
              return;
            }
          } catch (e) {
            console.warn("Failed to check Windows microphone permissions:", e);
            // If we can't check, proceed to main app and let them fix it there
          }
        }

        setOnboardingStep("done");
      } else {
        // New user - start full onboarding
        setIsReturningUser(false);
        setOnboardingStep("accessibility");
      }
    } catch (error) {
      console.error("Failed to check onboarding status:", error);
      setOnboardingStep("accessibility");
    }
  };

  const handleAccessibilityComplete = () => {
    // Returning users already have models, skip to main app
    // New users need to select a model
    // That screen can report completion more than once, a little late, which
    // must not bring back a step the user has already finished.
    setOnboardingStep((step) =>
      step === "accessibility" ? (isReturningUser ? "done" : "model") : step,
    );
  };

  // The English model is ready, so the Bangla download cannot slow it down.
  const handleModelSelected = () => setOnboardingStep("bangla");

  const handleBanglaChosen = (choice: BanglaChoice) => {
    // Online still needs a key, so go straight to where it is added.
    if (choice === "online") {
      setCurrentSection("models");
      setBanglaRequests(1);
    }
    setOnboardingStep("done");
  };

  // Rendered once around every step below (including onboarding) so
  // toast.error() calls surface to the user. sonner renders via a portal, so
  // its position in the tree doesn't affect layout. Without this, errors during
  // onboarding (e.g. a model download failing because blob.handy.computer is
  // unreachable) are silently swallowed and the wizard just appears to "blink".
  const toaster = (
    <Toaster
      theme="system"
      toastOptions={{
        unstyled: true,
        classNames: {
          toast:
            "bg-background border border-mid-gray/20 rounded-xl shadow-lg px-4 py-3 flex items-center gap-3 text-sm",
          title: "font-medium",
          description: "text-mid-gray",
          actionButton:
            "px-2 py-1 text-xs font-medium rounded-lg bg-control text-text hover:bg-logo-primary/25 cursor-pointer whitespace-nowrap",
        },
      }}
    />
  );

  // Still checking onboarding status
  if (onboardingStep === null) {
    return null;
  }

  // Select the content for the current step. The Toaster is rendered once, in a
  // stable wrapper around this node, so crossing between onboarding steps and
  // the main app never remounts it (which would drop any in-flight toast).
  let content: ReactNode;
  if (onboardingStep === "accessibility") {
    content = (
      <AccessibilityOnboarding onComplete={handleAccessibilityComplete} />
    );
  } else if (onboardingStep === "model") {
    content = <Onboarding onModelSelected={handleModelSelected} />;
  } else if (onboardingStep === "bangla") {
    content = <BanglaOnboarding onComplete={handleBanglaChosen} />;
  } else {
    content = (
      <div className="h-screen flex flex-col select-none cursor-default bg-background text-text">
        <ErrorBoundary context="What's New">
          <WhatsNewGate />
        </ErrorBoundary>
        {/* Main content area that takes remaining space */}
        <div className="flex-1 flex overflow-hidden">
          <Sidebar
            activeSection={currentSection}
            onSectionChange={(section) => {
              setCurrentSection(section);
              setBanglaRequests(0);
              setShowCredits(false);
            }}
          />
          {/* Scrollable content area */}
          <div className="flex-1 flex flex-col overflow-hidden bg-background">
            {/* Keyed, so every page opens at its top. */}
            <div
              key={currentSection}
              className="flex-1 overflow-y-auto [scrollbar-gutter:stable]"
            >
              <div className="flex flex-col items-center px-[clamp(1.25rem,4vw,2.5rem)] py-7 gap-5">
                <AccessibilityPermissions />
                <SecureInputWarning />
                {renderSettingsContent(
                  currentSection,
                  banglaRequests,
                  showCredits,
                  () => {
                    setCurrentSection("about");
                    setShowCredits(true);
                  },
                )}
              </div>
            </div>
          </div>
        </div>
      </div>
    );
  }

  return (
    <>
      {toaster}
      {content}
    </>
  );
}

export default App;
