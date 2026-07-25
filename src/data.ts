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
  why: string;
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
    why: "Reactivation follows an external cue rather than a staleness ranking — the one result in your library the refresh account has to explain away.",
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
    why: "Origin of the gain × need utility §2 rests on; the need term is the piece that maps onto the SR.",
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
    why: "Generative replay as a refresh mechanism in ML — the engineering echo the discussion would run outward to.",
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
    why: "The TD-error framing branch B died on. Precedent, not support.",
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
    why: "Carries the successor-representation half of the identity on its own — occupancy, not distance.",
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
    why: "One behavioural study currently holding a framework claim; the ledger flagged it as thin.",
  },
];

export const RUN_MODES = [
  { key: "single", label: "answer" },
  { key: "fork", label: "fork ×3" },
  { key: "duel", label: "duel" },
] as const;

export const SLASH_COMMANDS = ["/cite", "/contradict", "/manuscript", "/todo"];
