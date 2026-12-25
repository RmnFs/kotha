export interface ModelStateEvent {
  event_type: string;
  model_id?: string;
  model_name?: string;
  error?: string;
}

export interface RecordingErrorEvent {
  error_type: string;
  detail?: string;
}

/** Why a recording was not transcribed. Never contains what was said. */
export interface TranscriptionErrorEvent {
  error_type: string;
  provider: string;
  percentage: number | null;
}
