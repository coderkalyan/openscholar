export type Mode = "graph" | "thread" | "standing" | "draft";

export interface NavMode {
  key: Mode;
  label: string;
  badge: string;
  /** Only the Explore tab is implemented; the rest render disabled. */
  enabled: boolean;
}

export interface Paper {
  /** Full title, "Author Year — Short name". */
  title: string;
  meta: string;
  /** Cluster index into `clusterColors`. */
  cluster: number;
  x: number;
  y: number;
  /** Relevance to the live draft, 0–1. */
  relevance: number;
  cited: boolean;
  note: string;
}

export const NAV_MODES: NavMode[] = [
  { key: "graph", label: "Explore", badge: "", enabled: true },
  { key: "thread", label: "Thread", badge: "6", enabled: false },
  { key: "standing", label: "Standing", badge: "18", enabled: false },
  { key: "draft", label: "Manuscript", badge: "3", enabled: false },
];

export const clusterColors = ["#DC3C1E", "#F5F2EA", "#E8B33C"];

export const papers: Paper[] = [
  {
    title: "Foster & Wilson 2006 — Reverse replay",
    meta: "Rodent ephys · 2,410 cites",
    cluster: 0,
    x: 17,
    y: 20,
    relevance: 0.72,
    cited: true,
    note: 'Cited in §2 for the directional asymmetry. Your note: "reward-terminated — a value update, not a plan."',
  },
  {
    title: "Ólafsdóttir 2018 — Cued replay",
    meta: "Rodent ephys · 512 cites",
    cluster: 0,
    x: 12,
    y: 55,
    relevance: 0.94,
    cited: false,
    note: "Unread, and the Skeptic won two rounds with it. Highest-leverage gap in the corpus.",
  },
  {
    title: "Mattar & Daw 2018 — Prioritized memory access",
    meta: "Comp. neuro · 1,842 cites",
    cluster: 1,
    x: 40,
    y: 37,
    relevance: 0.97,
    cited: true,
    note: "The hinge. 14 annotations, cited four times in §2, source of the gain × need framing.",
  },
  {
    title: "Schaul 2016 — Prioritized experience replay",
    meta: "Machine learning · 6,100 cites",
    cluster: 1,
    x: 66,
    y: 20,
    relevance: 0.66,
    cited: true,
    note: "The engineering ancestor; discussion material, not framework.",
  },
  {
    title: "Stachenfeld 2017 — Predictive map",
    meta: "Comp. neuro · 1,930 cites",
    cluster: 1,
    x: 55,
    y: 62,
    relevance: 0.93,
    cited: true,
    note: "Where the SR enters. Second-densest annotations; §2 leans on it hardest.",
  },
  {
    title: "Momennejad 2017 — SR in human RL",
    meta: "Human cognition · 780 cites",
    cluster: 2,
    x: 79,
    y: 48,
    relevance: 0.58,
    cited: false,
    note: "Behavioural support. The Advocate wanted it in §2; the ledger calls it thin.",
  },
  {
    title: "Whittington 2020 — TEM",
    meta: "Comp. neuro · 1,120 cites",
    cluster: 1,
    x: 86,
    y: 79,
    relevance: 0.51,
    cited: false,
    note: "Alternative framing. Branch C revived it briefly, then dropped it.",
  },
  {
    title: "van de Ven 2020 — Brain-inspired replay",
    meta: "Machine learning · 940 cites",
    cluster: 2,
    x: 33,
    y: 84,
    relevance: 0.47,
    cited: false,
    note: "Continual-learning echo. Discussion only.",
  },
];

/** Index pairs into `papers`. */
export const edgePairs: [number, number][] = [
  [0, 2],
  [1, 0],
  [1, 2],
  [2, 3],
  [2, 4],
  [3, 7],
  [4, 5],
  [4, 6],
  [5, 2],
  [7, 3],
  [4, 7],
];

/** One dispatch mode within a composer — what the send button will actually do. */
export interface ComposerAct {
  key: string;
  label: string;
  /** Send-button label. */
  btn: string;
  placeholder: string;
}

export interface ComposerSpec {
  /** Left-hand label on the dispatch row: what dispatching means on this tab. */
  label: string;
  acts: ComposerAct[];
  cmds: string[];
}

/** The composer is per-tab: Explore fetches cards, Thread runs agents. */
export const COMPOSER: Record<Mode, ComposerSpec> = {
  graph: {
    label: "Fetch",
    acts: [
      {
        key: "find",
        label: "find",
        btn: "Fetch",
        placeholder: "papers on… an author, a method, a DOI…",
      },
      {
        key: "counter",
        label: "counter-evidence",
        btn: "Scan",
        placeholder: "a claim to find counter-evidence for…",
      },
      {
        key: "outward",
        label: "outward",
        btn: "Follow",
        placeholder: "a paper to follow forward or back…",
      },
    ],
    cmds: ["/doi", "/author", "/since"],
  },
  thread: {
    label: "Dispatch",
    acts: [
      {
        key: "single",
        label: "answer",
        btn: "Run",
        placeholder: "ask, argue, or capture a thought…",
      },
      {
        key: "fork",
        label: "fork ×3",
        btn: "Fork",
        placeholder: "a question worth three agents…",
      },
      {
        key: "duel",
        label: "duel",
        btn: "Duel",
        placeholder: "a claim you want attacked…",
      },
    ],
    cmds: ["/cite", "/contradict", "/manuscript", "/todo"],
  },
  standing: {
    label: "Ask the board",
    acts: [
      {
        key: "ask",
        label: "ask",
        btn: "Answer",
        placeholder: "what has changed since week 26…",
      },
      {
        key: "sweep",
        label: "sweep",
        btn: "Sweep",
        placeholder: "a set of claims to re-check…",
      },
      {
        key: "plan",
        label: "plan",
        btn: "Plan",
        placeholder: "a goal to break into todos…",
      },
    ],
    cmds: ["/stale", "/blocked", "/todo"],
  },
  draft: {
    label: "Revise",
    acts: [
      {
        key: "revise",
        label: "revise",
        btn: "Suggest",
        placeholder: "how §2 should read instead…",
      },
      {
        key: "support",
        label: "support",
        btn: "Find",
        placeholder: "a sentence that needs a source…",
      },
      {
        key: "check",
        label: "check",
        btn: "Check",
        placeholder: "ask what is unsupported…",
      },
    ],
    cmds: ["\\cite", "\\evidence", "\\claim"],
  },
};
