export type Tone = "ok" | "warning" | "error" | "neutral";

export type SummaryCard = {
  label: string;
  value: string;
  detail: string;
  tone: Tone;
};

export type QuotaWindowDisplay = {
  key: string;
  label: string;
  shortLabel: string;
  remainingLabel: string;
  remainingPercent: number | null;
  usedLabel: string;
  windowSize: string;
  resetAt: string;
  resetIn: string;
  usedPercent: number | null;
  tone: Tone;
  availability: "available" | "temporarily_unavailable";
  unavailableHint: string | null;
};

export type EndpointDisplay = {
  key: string;
  ok: boolean;
  status: string;
  meta: string;
};

export type ResetCreditDisplay = {
  key: string;
  title: string;
  status: string;
  grantedAt: string;
  expiresAt: string;
  remainingLabel: string;
  available: boolean;
};
