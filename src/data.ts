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

export interface QueueItem {
  id: string;
  title: string;
  authors: string;
  venue: string;
  arxiv: string;
  doi: string;
  status: string;
  tags: string[];
  /** Neutral one-line summary of the result itself. Truncated in the card. */
  why: string;
  /** The reading agent's take on why it matters here. Truncated in the card. */
  agent: string;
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

export const queueItems: QueueItem[] = [
  {
    id: "q1",
    title:
      "Coordinated grid and place cell replay during rest and cue-driven reactivation of remote places",
    authors: "H. F. Ólafsdóttir, D. Bush, C. Barry",
    venue: "Nat. Neurosci. 21(4), 2018",
    arxiv: "arXiv:1803.09112",
    doi: "doi:10.1038/s41593-018-0108-2",
    status: "in library · unread",
    tags: ["q-bio.NC", "replay", "blocks §2"],
    why: "Grid and place cell replay is coordinated during rest, and remote place representations reactivate when an external sensory cue is presented.",
    agent:
      "The one result in your library the refresh account has to explain away — cue, not staleness, sets the schedule. Blocks §2 until you read it.",
  },
  {
    id: "q2",
    title: "Prioritized memory access explains planning and hippocampal replay",
    authors: "M. G. Mattar, N. D. Daw",
    venue: "Nat. Neurosci. 21(11), 2018",
    arxiv: "arXiv:1806.02864",
    doi: "doi:10.1038/s41593-018-0232-z",
    status: "cited ×4",
    tags: ["q-bio.NC", "gain × need"],
    why: "Replay order is predicted by the utility of a memory access, factored into a gain term and a need term.",
    agent:
      "Source of the framing §2 rests on. The need term is the half that maps onto the SR — reread before you narrow the claim.",
  },
  {
    id: "q3",
    title:
      "Brain-inspired replay for continual learning with artificial neural networks",
    authors: "G. M. van de Ven, H. T. Siegelmann, A. S. Tolias",
    venue: "Nat. Commun. 11, 2020",
    arxiv: "arXiv:1809.10635",
    doi: "doi:10.1038/s41467-020-17866-1",
    status: "not in library",
    tags: ["cs.LG", "q-bio.NC"],
    why: "A generative model replays internally sampled experience, letting a network learn new tasks without storing old data.",
    agent:
      "Not in your library. Refresh appearing independently in engineering is the strongest version of your discussion section.",
  },
  {
    id: "q4",
    title: "Prioritized experience replay",
    authors: "T. Schaul, J. Quan, I. Antonoglou, D. Silver",
    venue: "ICLR 2016",
    arxiv: "arXiv:1511.05952",
    doi: "doi:10.48550/arXiv.1511.05952",
    status: "in library · skimmed",
    tags: ["cs.LG", "TD framing"],
    why: "Sampling transitions in proportion to TD error rather than uniformly makes replay-based learning substantially faster.",
    agent:
      "The framing branch B died on. Cite as precedent, not as support — the ordering it predicts is the one your data contradicts.",
  },
  {
    id: "q5",
    title: "The hippocampus as a predictive map",
    authors: "K. L. Stachenfeld, M. M. Botvinick, S. J. Gershman",
    venue: "Nat. Neurosci. 20(11), 2017",
    arxiv: "arXiv:1701.03448",
    doi: "doi:10.1038/nn.4650",
    status: "cited ×3",
    tags: ["q-bio.NC", "SR"],
    why: "Hippocampal place fields are better described as predictive successor representations than as spatial distance codes.",
    agent:
      "Carries the SR half of the identity on its own. Already cited three times; the safest load-bearing reference you have.",
  },
  {
    id: "q6",
    title: "The successor representation in human reinforcement learning",
    authors: "I. Momennejad, E. M. Russek, J. H. Cheong, et al.",
    venue: "Nat. Hum. Behav. 1, 2017",
    arxiv: "arXiv:1708.00098",
    doi: "doi:10.1038/s41562-017-0180-8",
    status: "cited ×1",
    tags: ["q-bio.NC", "thin support"],
    why: "Human behavioural revaluation data are consistent with learning a successor representation rather than a full model.",
    agent:
      "One behavioural study currently holding a framework claim. The ledger flagged §2 as thin here — either widen or narrow the wording.",
  },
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
