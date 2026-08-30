import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import "./App.css";

type Project = {
  id: string;
  title: string;
  initialIdea: string;
  stage: string;
  updatedAt: string;
};
type Candidate = { id: string; title: string; content: string; impact: string };
type CoverageItem = {
  id: string;
  label: string;
  status: "sufficient" | "partial" | "missing";
  summary: string;
};
type MemoryItem = {
  id: string;
  projectId: string;
  category: string;
  title: string;
  content: string;
  status: string;
  sourceText: string;
  reason: string;
  updatedAt: string;
};
type Turn = {
  understanding: string;
  confirmed: string[];
  provisional: string[];
  unresolved: string[];
  question: string;
  questionReason?: string;
  topicSaturated?: boolean;
  checkpoint?: string;
  readinessScore?: number;
  readyToFinish?: boolean;
  finishReason?: string;
  coverage?: CoverageItem[];
  candidates: Candidate[];
  memoryOps: MemoryItem[];
  provider: string;
  model: string;
};
type Message = {
  id: string;
  role: string;
  content: string;
  payloadJson?: string;
};
type Decision = {
  id: string;
  title: string;
  content: string;
  impact: string;
  status: string;
};
type Studio = {
  project: Project;
  messages: Message[];
  decisions: Decision[];
  memoryItems: MemoryItem[];
};
type Provider = {
  id: string;
  providerId: string;
  name: string;
  label: string;
  protocol: string;
  baseUrl: string;
  model: string;
  configured: boolean;
};
type Artifact = {
  id: string;
  projectId: string;
  kind: string;
  title: string;
  content: string;
  status: string;
  metadataJson: string;
  updatedAt: string;
};
type TaskRoute = { task: string; providerId: string };
type GuidancePreferences = { deferredFocuses: string[] };
type CharacterProfile = {
  id: string;
  projectId: string;
  name: string;
  role: "protagonist" | "opponent" | "supporting" | "character";
  status: string;
  updatedAt: string;
};
type CreativeGuidance = {
  id: string;
  module: (typeof stages)[number][0];
  stage: string;
  title: string;
  reason: string;
  enough: string;
  notNow: string;
};
type SettingCandidateData = {
  id: string;
  questionId: string;
  batchNo: number;
  title: string;
  content: string;
  impact: string;
  status: string;
  feedback: string;
};
type SettingQuestion = {
  id: string;
  semanticKey: string;
  question: string;
  originalQuestion: string;
  reason: string;
  answerHint: string;
  priority: "high" | "medium";
  status: string;
  authorAnswer: string;
  aiUnderstanding: string;
  guidanceLevel: number;
  candidates: SettingCandidateData[];
  updatedAt: string;
};
type SettingConflict = {
  existingItemId?: string;
  existingTitle?: string;
  newTitle?: string;
  description: string;
  impact: string;
  resolution?: string;
};
type SettingDraft = {
  id: string;
  sessionId: string;
  projectId: string;
  section: string;
  category: string;
  title: string;
  content: string;
  status: string;
  sourceText: string;
  reason: string;
  conflicts: SettingConflict[];
  updatedAt: string;
};
type SettingTurn = {
  understanding: string;
  sectionReady?: boolean;
  readinessScore?: number;
  readyReason?: string;
  conflicts?: SettingConflict[];
  candidates?: Candidate[];
  memoryOps?: SettingDraft[];
  provider?: string;
  model?: string;
  roundCount?: number;
  roundLimit?: number;
  reviewRequired?: boolean;
};
type SettingSession = {
  sessionId: string;
  section: string;
  sectionLabel: string;
  sessionNo: number;
  status: string;
  roundCount: number;
  roundLimit: number;
  stopReason: string;
  messages: Message[];
  questions: SettingQuestion[];
  draftItems: SettingDraft[];
  memoryItems: MemoryItem[];
  lastTurn?: SettingTurn;
};
type View = "home" | "new" | "studio" | "settings";

const stages = [
  ["interview", "访", "创作访谈"],
  ["setting", "设", "故事设定"],
  ["character", "人", "人物关系"],
  ["outline", "纲", "结构大纲"],
  ["voice", "声", "作者文风"],
  ["drafting", "写", "正文写作"],
  ["continuity", "线", "伏笔时间线"],
  ["editing", "审", "编辑审校"],
] as const;

const stagePhases: Record<(typeof stages)[number][0], string> = {
  interview: "发现故事",
  setting: "搭建故事",
  character: "搭建故事",
  outline: "搭建故事",
  continuity: "写作与维护",
  drafting: "写作与维护",
  voice: "写作与维护",
  editing: "写作与维护",
};

const vendorPresets = [
  {
    id: "openai",
    name: "GPT",
    protocol: "responses",
    baseUrl: "https://api.openai.com/v1",
    model: "gpt-5-mini",
  },
  { id: "zhipu", name: "智谱", protocol: "chat", baseUrl: "", model: "" },
  { id: "qwen", name: "千问", protocol: "chat", baseUrl: "", model: "" },
  {
    id: "custom",
    name: "自定义兼容接口",
    protocol: "chat",
    baseUrl: "",
    model: "",
  },
] as const;

const memoryStatusLabels: Record<string, string> = {
  confirmed: "已确定",
  provisional: "以后再想",
  unresolved: "以后再想",
  rejected: "历史记录",
  deprecated: "历史记录",
};

const memoryCategoryLabels: Record<string, string> = {
  premise: "故事种子",
  world: "世界观",
  character: "人物",
  relationship: "关系",
  plot: "剧情",
  theme: "主题",
  tone: "气质",
  style: "文风",
  audience: "读者",
  direction: "方向",
  story: "故事",
  rules: "特殊规则",
  ability: "特殊能力",
  ending: "结局",
};

function buildCreativeGuidance(
  memoryItems: MemoryItem[],
  artifacts: Artifact[],
) {
  const confirmed = memoryItems.filter((item) => item.status === "confirmed");
  const hasCategory = (...categories: string[]) =>
    confirmed.some((item) => categories.includes(item.category));
  const hasConfirmedArtifact = (kind: string) =>
    artifacts.some(
      (item) =>
        item.kind === kind && item.status === "confirmed" && item.content.trim(),
    );
  const hasAnyArtifact = (kind: string) =>
    artifacts.some((item) => item.kind === kind && item.content.trim());
  const hasRelationship = hasCategory("relationship");
  const hasMainConflict = hasCategory("plot");

  const candidates: Array<CreativeGuidance & { complete: boolean }> = [
    {
      id: "story_seed",
      module: "interview",
      stage: "发现故事",
      title: "把最初的故事想法说成一个清楚的故事种子",
      reason: "目前还没有能稳定约束后续创作的核心故事表达。",
      enough: "只需说清主角是谁、最想做什么、主要阻力是什么，不需要先想大纲。",
      notNow: "世界历史、完整力量表和结局细节都可以以后再想。",
      complete: hasCategory("premise", "story"),
    },
    {
      id: "core_rules",
      module: "setting",
      stage: "核心设定",
      title: "确认会直接改变主线的世界规则",
      reason: "故事种子已经出现，但人物能做什么、不能做什么还不足以支撑冲突。",
      enough: "只确认力量来源、能力边界、晋升门槛和最重要的社会影响。",
      notNow: "全部能力名称、九个势力的制度和普通人生活细节暂时不用补齐。",
      complete: hasCategory("world", "rules", "ability"),
    },
    {
      id: "character_relations",
      module: "character",
      stage: "核心人物",
      title: "整理会真正推动主线的核心人物与关系",
      reason: "主角和世界规则已经有基础，但关键同伴、对手以及关系变化还没有形成可用档案。",
      enough: "先确定2至3个关键人物，以及他们为何接近、为何冲突、彼此隐瞒什么。",
      notNow: "人物童年、完整能力表、所有配角和最终归宿都不需要现在确定。",
      complete: hasRelationship || hasConfirmedArtifact("character"),
    },
    {
      id: "main_conflict",
      module: "setting",
      stage: "故事骨架准备",
      title: "确认主角最先面对的主要矛盾",
      reason: "人物与世界可以成立，但还缺少一条能让事件真正开始推进的对立行动线。",
      enough: "只需知道谁在阻止主角、对方想得到什么，以及为什么冲突会在现在爆发。",
      notNow: "完整战争过程、最终决战和反派全部身世都可以留到大纲阶段。",
      complete: hasMainConflict,
    },
    {
      id: "story_spine",
      module: "outline",
      stage: "故事骨架",
      title: hasAnyArtifact("outline")
        ? "把现有故事骨架审阅成可用版本"
        : "建立第一版全书故事骨架",
      reason: "核心人物和主要矛盾已经具备，可以开始整理事件之间的因果。",
      enough: "先确定开端、三到五个重大选择、高潮和结局方向，不写逐章细节。",
      notNow: "章节数量、每场战斗、伏笔落点和精确时间线暂时不用确定。",
      complete: hasConfirmedArtifact("outline"),
    },
    {
      id: "author_voice",
      module: "voice",
      stage: "写作准备",
      title: "建立第一版作者声音与作品文风",
      reason: "故事骨架已经出现；正式写正文前，先决定哪些个人表达要保留、哪些习惯要提升。",
      enough: "一份代表性样文，或先确认叙事视角、语言密度、节奏和明确不要的AI模板感。",
      notNow: "不需要一次定义所有修辞、全部人物口癖或永久不变的风格规则。",
      complete: hasConfirmedArtifact("voice"),
    },
    {
      id: "first_chapter",
      module: "drafting",
      stage: "正文创作",
      title: hasAnyArtifact("chapter")
        ? "继续当前章节，让故事真正向前变化"
        : "确定开篇处境并写出第一个场景",
      reason: "已有故事骨架，继续增加宏观设定的收益已经低于开始写作。",
      enough: "只需完成一个有视角、目标、阻力、转折和章末变化的场景。",
      notNow: "后续章节、完整伏笔网和终章表现等正文出现后再维护。",
      complete: hasAnyArtifact("chapter"),
    },
    {
      id: "continuity_pass",
      module: "continuity",
      stage: "写作与维护",
      title: "记录正文已经产生的伏笔、时间和人物状态",
      reason: "正文已经开始，需要防止新章节与已写事实互相冲突。",
      enough: "只记录正文已经出现的事实和未回收伏笔，不预先设计整本时间线。",
      notNow: "尚未写进正文的未来事件不需要提前填满。",
      complete: hasConfirmedArtifact("continuity"),
    },
  ];
  return candidates.filter((item) => !item.complete);
}

function CreativeGuidanceCard({
  guidance,
  lastCompleted,
  laterItems,
  deferredCount,
  compact = false,
  onStart,
  onChange,
  onDefer,
  onRestore,
}: {
  guidance: CreativeGuidance | null;
  lastCompleted: string;
  laterItems: MemoryItem[];
  deferredCount: number;
  compact?: boolean;
  onStart: () => void;
  onChange: () => void;
  onDefer: () => void;
  onRestore: () => void;
}) {
  return (
    <section className={`creative-guidance-card ${compact ? "compact" : ""}`}>
      <header>
        <div>
          <span>上次完成：{lastCompleted}</span>
          <h2>{guidance ? "接下来建议讨论" : "当前没有必须推进的事项"}</h2>
        </div>
        {guidance && <b>{guidance.stage}</b>}
      </header>
      {guidance ? (
        <>
          <h3>{guidance.title}</h3>
          <p>{guidance.reason}</p>
          <div className="guidance-enough">
            <b>聊到这里就够了</b>
            <span>{guidance.enough}</span>
          </div>
          {!compact && (
            <details>
              <summary>哪些内容不用现在想</summary>
              <p>{guidance.notNow}</p>
              {laterItems.length > 0 && (
                <p>
                  已经留到以后：{laterItems.map((item) => item.title).join("、")}
                </p>
              )}
            </details>
          )}
          <footer>
            <button className="primary" onClick={onStart}>
              从这里继续
            </button>
            <button onClick={onChange}>换一个方向</button>
            <button onClick={onDefer}>以后再说</button>
          </footer>
        </>
      ) : (
        <p>
          可以自由选择今天想写的内容；如果想重新查看系统建议，可以恢复之前延后的方向。
        </p>
      )}
      {deferredCount > 0 && (
        <button className="restore-guidance" onClick={onRestore}>
          恢复已延后的方向（{deferredCount}）
        </button>
      )}
    </section>
  );
}

export default function App() {
  const [view, setView] = useState<View>("home");
  const [projects, setProjects] = useState<Project[]>([]);
  const [studio, setStudio] = useState<Studio | null>(null);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [providerId, setProviderId] = useState("");
  const [turn, setTurn] = useState<Turn | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  async function refreshHome() {
    setProjects(await invoke<Project[]>("list_projects"));
  }
  async function refreshProviders() {
    setProviders(await invoke<Provider[]>("list_providers"));
  }
  useEffect(() => {
    refreshHome();
    refreshProviders();
  }, []);

  async function openProject(id: string) {
    setLoading(true);
    setError("");
    try {
      const data = await invoke<Studio>("load_studio", { projectId: id });
      setStudio(data);
      const payload = [...data.messages]
        .reverse()
        .find((m) => m.payloadJson)?.payloadJson;
      setTurn(payload ? JSON.parse(payload) : null);
      setView("studio");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setLoading(false);
    }
  }
  async function createProject(title: string, initialIdea: string) {
    setLoading(true);
    const project = await invoke<Project>("create_project", {
      title,
      initialIdea,
    });
    await refreshHome();
    await openProject(project.id);
  }
  async function send(content: string) {
    if (!studio) return;
    setLoading(true);
    setError("");
    try {
      const next = await invoke<Turn>("generate_turn", {
        projectId: studio.project.id,
        content,
        providerId: providerId || null,
      });
      setTurn(next);
      setStudio(
        await invoke<Studio>("load_studio", { projectId: studio.project.id }),
      );
    } catch (reason) {
      setError(String(reason));
      setStudio(
        await invoke<Studio>("load_studio", { projectId: studio.project.id }),
      );
    } finally {
      setLoading(false);
    }
  }
  async function decide(candidate: Candidate, status: string) {
    if (!studio) return;
    await invoke("save_decision", {
      projectId: studio.project.id,
      ...candidate,
      status,
    });
    setStudio(
      await invoke<Studio>("load_studio", { projectId: studio.project.id }),
    );
  }
  async function updateMemoryStatus(memoryId: string, status: string) {
    if (!studio) return;
    await invoke("update_memory_status", {
      projectId: studio.project.id,
      memoryId,
      status,
    });
    setStudio(
      await invoke<Studio>("load_studio", { projectId: studio.project.id }),
    );
  }
  async function rebuildMemory() {
    if (!studio) return 0;
    const recovered = await invoke<MemoryItem[]>("rebuild_interview_memory", {
      projectId: studio.project.id,
      providerId: providerId || null,
    });
    setStudio(
      await invoke<Studio>("load_studio", { projectId: studio.project.id }),
    );
    return recovered.length;
  }
  async function finishInterview() {
    if (!studio) return;
    await invoke<Artifact>("finish_interview", {
      projectId: studio.project.id,
    });
    setStudio(
      await invoke<Studio>("load_studio", { projectId: studio.project.id }),
    );
  }
  function goHome() {
    refreshHome();
    setView("home");
    setStudio(null);
    setTurn(null);
  }

  return (
    <div className="desktop-app">
      <header className="titlebar" data-tauri-drag-region>
        <button className="brand" onClick={goHome}>
          <span>墨</span>
          <strong>小说共创台</strong>
        </button>
        <div className="local-badge">本机创作空间</div>
        <button className="text-button" onClick={() => setView("settings")}>
          模型与数据
        </button>
      </header>
      {view === "home" && (
        <Home
          projects={projects}
          onNew={() => setView("new")}
          onOpen={openProject}
        />
      )}
      {view === "new" && (
        <NewProject
          loading={loading}
          onBack={goHome}
          onCreate={createProject}
        />
      )}
      {view === "studio" && studio && (
        <StudioView
          studio={studio}
          turn={turn}
          providers={providers}
          providerId={providerId}
          setProviderId={setProviderId}
          loading={loading}
          error={error}
          onBack={goHome}
          onSend={send}
          onDecide={decide}
          onMemoryStatus={updateMemoryStatus}
          onRebuildMemory={rebuildMemory}
          onFinishInterview={finishInterview}
        />
      )}
      {view === "settings" && (
        <Settings
          providers={providers}
          onBack={goHome}
          onSaved={refreshProviders}
        />
      )}
      {loading && view === "home" && (
        <div className="loading-cover">正在打开创作空间……</div>
      )}
    </div>
  );
}

function Home({
  projects,
  onNew,
  onOpen,
}: {
  projects: Project[];
  onNew: () => void;
  onOpen: (id: string) => void;
}) {
  return (
    <main className="home-view">
      <section className="home-hero">
        <p className="eyebrow">PRIVATE WRITING DESK</p>
        <h1>
          故事留在你的电脑里，
          <br />
          想象力可以去任何地方。
        </h1>
        <p>从模糊灵感到人物、世界和大纲。AI 提供方向，你保留最终决定。</p>
        <button className="primary" onClick={onNew}>
          开始一个新故事
        </button>
      </section>
      <section className="bookshelf">
        <header>
          <div>
            <p className="eyebrow">你的创作书桌</p>
            <h2>最近的故事</h2>
          </div>
          <button onClick={onNew}>＋ 新建项目</button>
        </header>
        {projects.length ? (
          <div className="book-grid">
            {projects.map((project) => (
              <button
                className="book-card"
                onClick={() => onOpen(project.id)}
                key={project.id}
              >
                <span>灵感探索</span>
                <h3>{project.title}</h3>
                <p>{project.initialIdea || "还在等待第一句话。"}</p>
                <footer>
                  继续共创 <b>→</b>
                </footer>
              </button>
            ))}
          </div>
        ) : (
          <div className="empty-state">
            <i>稿</i>
            <h3>书桌还是空的</h3>
            <p>不用先想好大纲，带着最粗糙的念头进来。</p>
            <button className="primary" onClick={onNew}>
              写下第一颗种子
            </button>
          </div>
        )}
      </section>
    </main>
  );
}

function NewProject({
  loading,
  onBack,
  onCreate,
}: {
  loading: boolean;
  onBack: () => void;
  onCreate: (title: string, idea: string) => void;
}) {
  const [title, setTitle] = useState("");
  const [idea, setIdea] = useState("");
  return (
    <main className="form-view">
      <button className="back" onClick={onBack}>
        ← 返回书桌
      </button>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          onCreate(title, idea);
        }}
      >
        <p className="eyebrow">故事种子</p>
        <h1>现在不需要想得很完整。</h1>
        <p className="lead">
          一个画面、一种关系、一个人物，或者一个“如果……会怎样”，都足够开始。
        </p>
        <label>
          暂定书名
          <input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="例如：雾中来信"
          />
        </label>
        <label>
          最初的想法
          <textarea
            required
            rows={8}
            value={idea}
            onChange={(e) => setIdea(e.target.value)}
            placeholder="例如：一个能看见死者最后记忆的人，却开始怀疑自己的记忆是别人伪造的……"
          />
        </label>
        <div className="hints">
          <span>可以很短</span>
          <span>不会自动成为正式设定</span>
          <span>数据保存在本机</span>
        </div>
        <button className="primary full" disabled={loading || !idea.trim()}>
          {loading ? "正在创建……" : "进入创作访谈"}
        </button>
      </form>
    </main>
  );
}

function StudioView({
  studio,
  turn,
  providers,
  providerId,
  setProviderId,
  loading,
  error,
  onBack,
  onSend,
  onDecide,
  onMemoryStatus,
  onRebuildMemory,
  onFinishInterview,
}: {
  studio: Studio;
  turn: Turn | null;
  providers: Provider[];
  providerId: string;
  setProviderId: (id: string) => void;
  loading: boolean;
  error: string;
  onBack: () => void;
  onSend: (value: string) => void;
  onDecide: (c: Candidate, status: string) => void;
  onMemoryStatus: (id: string, status: string) => void;
  onRebuildMemory: () => Promise<number>;
  onFinishInterview: () => Promise<void>;
}) {
  const [text, setText] = useState("");
  const [module, setModule] = useState<(typeof stages)[number][0]>("interview");
  const [rebuilding, setRebuilding] = useState(false);
  const [memoryNotice, setMemoryNotice] = useState("");
  const [finishing, setFinishing] = useState(false);
  const [routeArtifacts, setRouteArtifacts] = useState<Artifact[]>([]);
  const [deferredFocuses, setDeferredFocuses] = useState<string[]>([]);
  const [guidanceIndex, setGuidanceIndex] = useState(0);
  useEffect(() => {
    invoke<Artifact[]>("list_artifacts", {
      projectId: studio.project.id,
      kind: null,
    })
      .then(setRouteArtifacts)
      .catch(() => setRouteArtifacts([]));
  }, [studio.project.id, module]);
  useEffect(() => {
    invoke<GuidancePreferences>("get_guidance_preferences", {
      projectId: studio.project.id,
    })
      .then((value) => setDeferredFocuses(value.deferredFocuses))
      .catch(() => setDeferredFocuses([]));
  }, [studio.project.id]);
  const guidanceOptions = useMemo(
    () =>
      buildCreativeGuidance(studio.memoryItems, routeArtifacts).filter(
        (item) => !deferredFocuses.includes(item.id),
      ),
    [deferredFocuses, routeArtifacts, studio.memoryItems],
  );
  const currentGuidance = guidanceOptions.length
    ? guidanceOptions[guidanceIndex % guidanceOptions.length]
    : null;
  const lastCompleted = useMemo(
    () =>
      studio.memoryItems.find((item) => item.status === "confirmed")?.title ||
      "项目已经建立，等待继续创作",
    [studio.memoryItems],
  );
  const laterItems = useMemo(
    () =>
      studio.memoryItems
        .filter((item) =>
          ["provisional", "unresolved"].includes(item.status),
        )
        .slice(0, 3),
    [studio.memoryItems],
  );

  async function deferCurrentGuidance() {
    if (!currentGuidance) return;
    const result = await invoke<GuidancePreferences>(
      "set_guidance_deferred",
      {
        projectId: studio.project.id,
        focusId: currentGuidance.id,
        deferred: true,
      },
    );
    setDeferredFocuses(result.deferredFocuses);
    setGuidanceIndex(0);
  }

  async function restoreGuidance() {
    const result = await invoke<GuidancePreferences>(
      "set_guidance_deferred",
      {
        projectId: studio.project.id,
        focusId: "*",
        deferred: false,
      },
    );
    setDeferredFocuses(result.deferredFocuses);
    setGuidanceIndex(0);
  }
  const coverage = useMemo<CoverageItem[]>(() => {
    if (turn?.coverage?.length) return turn.coverage;
    const has = (...categories: string[]) =>
      studio.memoryItems.some(
        (item) =>
          categories.includes(item.category) &&
          !["rejected", "deprecated"].includes(item.status),
      );
    return [
      {
        id: "seed",
        label: "故事种子",
        status: has("premise", "story") ? "partial" : "missing",
        summary: "核心想法与阅读承诺",
      },
      {
        id: "foundation",
        label: "故事基础",
        status: has("world", "character", "relationship")
          ? "partial"
          : "missing",
        summary: "主角、目标、关系与世界边界",
      },
      {
        id: "spine",
        label: "全书骨架",
        status: has("plot", "direction") ? "partial" : "missing",
        summary: "主要选择、代价与结局方向",
      },
      {
        id: "tone",
        label: "作品气质",
        status: has("tone", "style", "audience") ? "partial" : "missing",
        summary: "视角、节奏与情绪",
      },
      {
        id: "opening",
        label: "开篇准备",
        status: has("opening") ? "partial" : "missing",
        summary: "第一卷目标与人物初始状态",
      },
    ];
  }, [studio.memoryItems, turn?.coverage]);
  const saved = useMemo(
    () => new Set(studio.decisions.map((d) => `${d.title}:${d.content}`)),
    [studio.decisions],
  );
  const adaptiveRoute = useMemo(() => {
    const usable = studio.memoryItems.filter(
      (item) => !["rejected", "deprecated"].includes(item.status),
    );
    const categories = new Set(usable.map((item) => item.category));
    const hasArtifact = (kind: string) =>
      routeArtifacts.some((item) => item.kind === kind && item.content.trim());
    const namedMaterial = [
      categories.has("character") && "人物",
      (categories.has("premise") || categories.has("story")) && "故事种子",
      (categories.has("plot") || categories.has("direction")) && "剧情方向",
      (categories.has("world") ||
        categories.has("rules") ||
        categories.has("ability")) &&
        "世界规则",
      (categories.has("tone") || categories.has("style")) && "作品气质",
    ].filter(Boolean) as string[];
    const interviewReady =
      studio.project.stage !== "inspiration" || Boolean(turn?.readyToFinish);
    const hasFoundation =
      categories.has("character") &&
      (categories.has("world") || categories.has("plot") || categories.has("rules"));
    let recommended: (typeof stages)[number][0] = "interview";
    let reason = "先把现在唯一的人物、爽点、画面或情绪说清楚，不需要提前准备大纲。";
    if (interviewReady || studio.messages.length >= 8) {
      recommended = hasFoundation ? "character" : "setting";
      reason = hasFoundation
        ? "故事基础已经出现，适合先把会推动主线的人物与关系稳定下来。"
        : "故事种子已有轮廓，下一步只补会影响人物和主线的必要设定。";
    }
    if (hasArtifact("character")) {
      recommended = "outline";
      reason = "核心人物已经有记录，可以开始整理目标、阻力、选择与代价，不必先想完整章纲。";
    }
    if (hasArtifact("outline")) {
      recommended = hasArtifact("voice") ? "drafting" : "voice";
      reason = hasArtifact("voice")
        ? "已有故事骨架和作品声音，可以先写最清楚的场景；伏笔和时间线会随着正文出现再维护。"
        : "故事骨架已经出现，正式写正文前先建立一份够用的作者声音；不需要一次把文风想得很细。";
    }
    if (hasArtifact("chapter")) {
      recommended = hasArtifact("continuity") ? "editing" : "continuity";
      reason = hasArtifact("continuity")
        ? "已经有正文和连续性记录，可以进入审校，也可以继续写作。"
        : "正文已经开始，适合把实际出现的伏笔、时间和人物状态记录下来。";
    }
    if (currentGuidance) {
      recommended = currentGuidance.module;
      reason = currentGuidance.reason;
    }
    return {
      recommended,
      material: namedMaterial.length
        ? `已识别：${namedMaterial.slice(0, 3).join("、")}`
        : "目前只有一颗模糊种子",
      reason,
    };
  }, [currentGuidance, routeArtifacts, studio.memoryItems, studio.messages.length, studio.project.stage, turn?.readyToFinish]);
  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    if (text.trim()) {
      onSend(text.trim());
      setText("");
    }
  };
  return (
    <main className="studio">
      <aside className="stage-rail">
        <button className="back" onClick={onBack}>
          ← 所有故事
        </button>
        <div className="progress">
          <span>自适应创作路线</span>
          <b>不是固定八步</b>
        </div>
        <CreativeGuidanceCard
          compact
          guidance={currentGuidance}
          lastCompleted={lastCompleted}
          laterItems={laterItems}
          deferredCount={deferredFocuses.length}
          onStart={() =>
            currentGuidance && setModule(currentGuidance.module)
          }
          onChange={() =>
            setGuidanceIndex((current) =>
              guidanceOptions.length ? current + 1 : current,
            )
          }
          onDefer={() => void deferCurrentGuidance()}
          onRestore={() => void restoreGuidance()}
        />
        {stages.map(([id, glyph, label], index) => {
          const previousPhase = index ? stagePhases[stages[index - 1][0]] : "";
          const recommendedIndex = stages.findIndex(
            (stage) => stage[0] === adaptiveRoute.recommended,
          );
          const status =
            module === id
              ? "当前"
              : adaptiveRoute.recommended === id
                ? "建议"
                : index > recommendedIndex + 1
                  ? "稍后"
                  : "可进入";
          return (
            <div className="stage-route-item" key={id}>
              {stagePhases[id] !== previousPhase && (
                <span className="stage-phase">{stagePhases[id]}</span>
              )}
              <button
                className={`${module === id ? "stage active" : "stage"} ${adaptiveRoute.recommended === id ? "recommended" : ""}`}
                onClick={() => setModule(id)}
              >
                <i>{glyph}</i>
                {label}
                <small>{status}</small>
              </button>
            </div>
          );
        })}
        <div className="stage-note">
          <span>项目原则</span>
          <strong>候选不等于设定</strong>
          <p>只有你明确确认的内容，才会约束后续正文。</p>
        </div>
      </aside>
      {module === "interview" ? (
        <>
          <section className="dialogue">
            <header>
              <span>01</span>
              <div>
                <p>故事种子 · 创作访谈</p>
                <h1>{studio.project.title}</h1>
              </div>
            </header>
            {!turn && (
              <article className="ai-message">
                <i>AI</i>
                <div>
                  <b>创作导演</b>
                  <p>
                    我不会急着替你补完设定。先从故事种子里，找出真正值得追下去的部分。
                  </p>
                  <blockquote>{studio.project.initialIdea}</blockquote>
                </div>
              </article>
            )}
            {studio.messages.slice(-4).map((message) => (
              <article
                className={
                  message.role === "user" ? "author-message" : "ai-message"
                }
                key={message.id}
              >
                {message.role === "assistant" && <i>AI</i>}
                <div>
                  <b>{message.role === "user" ? "你" : "创作导演"}</b>
                  <p>{message.content}</p>
                </div>
              </article>
            ))}
            {turn?.memoryOps?.length ? (
              <section className="turn-memory">
                <header>
                  <b>本轮已从你的回答中提取</b>
                  <span>不需要选择候选，也会持续记住</span>
                </header>
                <div>
                  {turn.memoryOps.map((item) => (
                    <article className={`memory-${item.status}`} key={item.id}>
                      <span>
                        {memoryStatusLabels[item.status] || item.status}
                      </span>
                      <b>{item.title}</b>
                      <p>{item.content}</p>
                    </article>
                  ))}
                </div>
              </section>
            ) : null}
            {turn?.checkpoint && (
              <section className="interview-checkpoint">
                <b>阶段检查点</b>
                <p>{turn.checkpoint}</p>
              </section>
            )}
            <section className="question">
              <span>
                {turn?.topicSaturated
                  ? "当前话题信息已足够，转向全局缺口"
                  : "本轮只确认一件高影响事项"}
              </span>
              <h2>
                {turn?.question ||
                  "这个故事里，你最不愿意放弃的画面、关系或情绪是什么？"}
              </h2>
              <p>
                {turn?.questionReason ||
                  "只追问会影响人物选择、主线、硬规则、结局或开篇的内容。"}
              </p>
            </section>
            {turn?.candidates?.length ? (
              <section className="candidates">
                <header>
                  <b>创作方向</b>
                  <span>由你决定什么进入正式设定</span>
                </header>
                <div>
                  {turn.candidates.map((candidate) => {
                    const isSaved = saved.has(
                      `${candidate.title}:${candidate.content}`,
                    );
                    return (
                      <article key={candidate.id}>
                        <h3>{candidate.title}</h3>
                        <p>{candidate.content}</p>
                        <small>{candidate.impact}</small>
                        <footer>
                          <button
                            disabled={isSaved}
                            onClick={() => onDecide(candidate, "confirmed")}
                          >
                            {isSaved ? "已保存" : "确认采用"}
                          </button>
                          <button
                            disabled={isSaved}
                            onClick={() => onDecide(candidate, "provisional")}
                          >
                            暂时保留
                          </button>
                        </footer>
                      </article>
                    );
                  })}
                </div>
              </section>
            ) : null}
            {error && <p className="error">{error}</p>}
            <form className="composer" onSubmit={submit}>
              <label>你的想法</label>
              <textarea
                rows={4}
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="写下直觉就好，不需要先整理成完整答案……"
              />
              <footer>
                <span>你的自由回答会自动提取到设定账本，可随时修改状态。</span>
                <button disabled={loading || !text.trim()}>
                  {loading ? "正在思考……" : "继续讨论"}
                </button>
              </footer>
            </form>
          </section>
          <aside className="facts">
            <header>
              <div>
                <p>持续记忆</p>
                <h2>设定账本</h2>
              </div>
              <span>{studio.memoryItems.length} 项</span>
            </header>
            <section className="readiness-card">
              <header>
                <div>
                  <span>访谈准备度</span>
                  <b>{turn?.readinessScore ?? 0}%</b>
                </div>
                <i className={turn?.readyToFinish ? "ready" : ""}>
                  {turn?.readyToFinish ? "可以结束" : "继续覆盖"}
                </i>
              </header>
              <div className="readiness-bar">
                <i
                  style={{
                    width: `${Math.max(0, Math.min(100, turn?.readinessScore ?? 0))}%`,
                  }}
                />
              </div>
              <div className="coverage-map">
                {coverage.map((item) => (
                  <article key={item.id}>
                    <i className={`coverage-${item.status}`} />
                    <div>
                      <b>{item.label}</b>
                      <small>{item.summary}</small>
                    </div>
                    <span>
                      {item.status === "sufficient"
                        ? "充足"
                        : item.status === "partial"
                          ? "部分"
                          : "缺失"}
                    </span>
                  </article>
                ))}
              </div>
              <p>
                {turn?.finishReason ||
                  "进行一轮新版访谈后，AI会根据全局覆盖情况判断是否适合进入故事设定。"}
              </p>
              <button
                className="finish-interview"
                disabled={finishing}
                onClick={async () => {
                  setFinishing(true);
                  try {
                    await onFinishInterview();
                    setModule("setting");
                  } catch (reason) {
                    setMemoryNotice(String(reason));
                  } finally {
                    setFinishing(false);
                  }
                }}
              >
                {finishing
                  ? "正在生成交接总结……"
                  : turn?.readyToFinish
                    ? "生成总结并进入故事设定"
                    : "提前结束并生成总结"}
              </button>
            </section>
            <div className="memory-legend">
              <span>
                已确定{" "}
                {
                  studio.memoryItems.filter((i) => i.status === "confirmed")
                    .length
                }
              </span>
              <span>
                以后再想{" "}
                {
                  studio.memoryItems.filter((i) =>
                    ["provisional", "unresolved"].includes(i.status),
                  ).length
                }
              </span>
              <span>
                历史记录{" "}
                {
                  studio.memoryItems.filter((i) =>
                    ["rejected", "deprecated"].includes(i.status),
                  ).length
                }
              </span>
            </div>
            {studio.messages.length > 0 && (
              <button
                className="rebuild-memory"
                disabled={rebuilding}
                onClick={async () => {
                  setRebuilding(true);
                  setMemoryNotice("");
                  try {
                    const count = await onRebuildMemory();
                    setMemoryNotice(
                      count
                        ? `已从历史访谈恢复 ${count} 条记忆`
                        : "历史内容已整理，没有发现遗漏",
                    );
                  } catch (reason) {
                    setMemoryNotice(String(reason));
                  } finally {
                    setRebuilding(false);
                  }
                }}
              >
                {rebuilding ? "正在整理历史……" : "整理历史访谈"}
              </button>
            )}
            {memoryNotice && <p className="memory-notice">{memoryNotice}</p>}
            {studio.memoryItems.length ? (
              <div className="memory-ledger">
                {studio.memoryItems
                  .filter(
                    (item) =>
                      !["rejected", "deprecated"].includes(item.status),
                  )
                  .slice(0, 12)
                  .map((item) => (
                  <article className={`memory-${item.status}`} key={item.id}>
                    <header>
                      <span>
                        {memoryCategoryLabels[item.category] || item.category}
                      </span>
                      <select
                        aria-label={`${item.title}的状态`}
                        value={item.status}
                        onChange={(e) =>
                          onMemoryStatus(item.id, e.target.value)
                        }
                      >
                        <option value="confirmed">已确定</option>
                        <option value="provisional">以后再想</option>
                        <option value="unresolved">以后再想（有冲突）</option>
                        <option value="deprecated">移入历史记录</option>
                      </select>
                    </header>
                    <h3>{item.title}</h3>
                    <p>{item.content}</p>
                    {item.reason && <small>{item.reason}</small>}
                  </article>
                ))}
              </div>
            ) : (
              <div className="no-facts">
                直接说出你的想法，AI会从自由回答中提取设定并记录在这里。
              </div>
            )}
            <div className="model-route">
              <b>本轮模型</b>
              <select
                value={providerId}
                onChange={(e) => setProviderId(e.target.value)}
              >
                <option value="">自动选择</option>
                {providers.map((provider) => (
                  <option
                    value={provider.id}
                    disabled={!provider.configured}
                    key={provider.id}
                  >
                    {provider.label}
                    {provider.configured
                      ? ` · ${provider.model}`
                      : "（未配置）"}
                  </option>
                ))}
              </select>
              <small>
                {turn
                  ? `${turn.provider} · ${turn.model}`
                  : "没有模型密钥时使用演示模式"}
              </small>
            </div>
          </aside>
        </>
      ) : module === "setting" || module === "character" ? (
        <SettingDialogueWorkspace
          key={module}
          module={module}
          project={studio.project}
          guidance={currentGuidance}
          lastCompleted={lastCompleted}
          laterItems={laterItems}
          deferredCount={deferredFocuses.length}
          onNavigate={setModule}
          onChangeGuidance={() =>
            setGuidanceIndex((current) =>
              guidanceOptions.length ? current + 1 : current,
            )
          }
          onDeferGuidance={() => void deferCurrentGuidance()}
          onRestoreGuidance={() => void restoreGuidance()}
        />
      ) : (
        <ArtifactWorkspace project={studio.project} module={module} />
      )}
    </main>
  );
}

const settingSections = [
  {
    id: "premise",
    glyph: "承",
    label: "一句话故事与类型承诺",
    description: "主角、目标、阻力、独特风险与阅读体验",
    prompt:
      "先用你自己的话说：这是谁的故事、他最想得到什么、最大的阻力是什么？",
    questions: [
      ["protagonist", "主角最想得到什么？", "决定主线方向"],
      ["obstacle", "阻止主角的最大力量是什么？", "决定核心冲突"],
      ["promise", "你最希望读者持续获得哪种体验？", "决定类型承诺"],
    ],
  },
  {
    id: "world",
    glyph: "界",
    label: "世界权力与资源",
    description: "权力、资源、秩序、阶层与普通人的生活",
    prompt:
      "先说你已经确定的世界规则：谁掌握权力和资源，这种秩序怎样影响主角？",
    questions: [
      ["power", "谁掌握最重要的权力？", "决定世界秩序"],
      ["resource", "最稀缺的资源是什么？", "决定利益冲突"],
      ["daily", "这种秩序怎样影响主角和普通人？", "让世界进入剧情"],
    ],
  },
  {
    id: "rules",
    glyph: "律",
    label: "特殊能力规则",
    description: "来源、边界、代价、克制与社会影响",
    prompt:
      "先说已经想好的力量体系。优先讲来源、边界和代价，不必列出所有招式。",
    questions: [
      ["source", "力量从哪里来？", "确定规则根基"],
      ["limit", "力量不能做到什么？", "避免能力失控"],
      ["cost", "使用力量必须付出什么代价？", "制造选择压力"],
    ],
  },
  {
    id: "ending",
    glyph: "终",
    label: "主题与结局方向",
    description: "主题问题、外部结果、人物得失与关系归宿",
    prompt: "先说你希望故事最后留下什么结果或感受，以及不可牺牲的部分。",
    questions: [
      ["outcome", "外部目标最终是否完成？", "确定结局结果"],
      ["gain_loss", "主角最后得到什么、失去什么？", "确定人物弧光"],
      ["feeling", "最后希望读者留下什么感受？", "确定收束气质"],
    ],
  },
] as const;

type SettingOverviewTab = "current" | "later" | "history";

const settingOverviewGroups = [
  {
    id: "core",
    label: "故事核心",
    categories: ["premise", "story", "theme", "tone", "audience"],
  },
  {
    id: "character",
    label: "人物与关系",
    categories: ["character", "relationship"],
  },
  {
    id: "world",
    label: "世界与力量体系",
    categories: ["world", "rules", "ability"],
  },
  {
    id: "plot",
    label: "势力与剧情方向",
    categories: ["plot", "direction"],
  },
  { id: "ending", label: "结局", categories: ["ending"] },
  { id: "style", label: "叙事与文风", categories: ["style"] },
] as const;

function settingSourceLabel(item: MemoryItem) {
  const evidence = `${item.sourceText} ${item.reason}`;
  if (evidence.includes("候选方案")) return "AI方案经作者确认";
  if (evidence.includes("作者") || item.sourceText.trim()) return "来自作者表达";
  return "设定整理记录";
}

function inferCharacterName(item: MemoryItem) {
  const title = item.title.trim();
  const explicit = title.match(/^(.{1,18}?)[｜|]/)?.[1]?.trim();
  if (explicit) return explicit;
  if (title.startsWith("主角")) return "主角";
  const possessive = title.match(/^(.{1,12}?)的/)?.[1]?.trim();
  if (possessive) return possessive;
  const marker = title.match(
    /^(.{1,12}?)(?:核心欲望|最终选择|继承|未污染|人物档案|人物弧光|立场|目标|秘密|底线)/,
  )?.[1]?.trim();
  if (marker) return marker;
  if (item.content.trim().startsWith("主角")) return "主角";
  return "待归属人物";
}

function CharacterDossierOverview({
  items,
  profiles,
  onSelectCharacter,
  onDiscuss,
  guidance,
  lastCompleted,
  laterItems,
  deferredCount,
  onStartGuidance,
  onChangeGuidance,
  onDeferGuidance,
  onRestoreGuidance,
}: {
  items: MemoryItem[];
  profiles: CharacterProfile[];
  onSelectCharacter: (profile: CharacterProfile) => void;
  onDiscuss: () => void;
  guidance: CreativeGuidance | null;
  lastCompleted: string;
  laterItems: MemoryItem[];
  deferredCount: number;
  onStartGuidance: () => void;
  onChangeGuidance: () => void;
  onDeferGuidance: () => void;
  onRestoreGuidance: () => void;
}) {
  const [tab, setTab] = useState<"people" | "relationships" | "history">(
    "people",
  );
  const peopleItems = items.filter(
    (item) =>
      item.category === "character" &&
      ["confirmed", "provisional", "unresolved"].includes(item.status),
  );
  const relationshipItems = items.filter(
    (item) =>
      item.category === "relationship" &&
      ["confirmed", "provisional", "unresolved"].includes(item.status),
  );
  const historyItems = items.filter(
    (item) =>
      ["character", "relationship"].includes(item.category) &&
      ["rejected", "deprecated"].includes(item.status),
  );
  const factGroups = peopleItems.reduce((groups, item) => {
      const name = inferCharacterName(item);
      groups.set(name, [...(groups.get(name) || []), item]);
      return groups;
    }, new Map<string, MemoryItem[]>());
  const knownNames = new Set(profiles.map((profile) => profile.name));
  const dossiers: Array<[string, MemoryItem[], CharacterProfile | undefined]> = [
    ...profiles.map(
      (profile) =>
        [profile.name, factGroups.get(profile.name) || [], profile] as [
          string,
          MemoryItem[],
          CharacterProfile,
        ],
    ),
    ...Array.from(factGroups)
      .filter(([name]) => !knownNames.has(name))
      .map(([name, facts]) => [name, facts, undefined] as [
        string,
        MemoryItem[],
        undefined,
      ]),
  ];
  dossiers.sort(([left], [right]) => {
    if (left === "主角") return -1;
    if (right === "主角") return 1;
    if (left === "待归属人物") return 1;
    if (right === "待归属人物") return -1;
    return left.localeCompare(right, "zh-CN");
  });

  return (
    <section className="setting-overview character-dossier-overview">
      <CreativeGuidanceCard
        guidance={guidance}
        lastCompleted={lastCompleted}
        laterItems={laterItems}
        deferredCount={deferredCount}
        onStart={onStartGuidance}
        onChange={onChangeGuidance}
        onDefer={onDeferGuidance}
        onRestore={onRestoreGuidance}
      />
      <div className="setting-overview-tabs" role="tablist">
        <button
          className={tab === "people" ? "active" : ""}
          onClick={() => setTab("people")}
        >
          人物档案 <b>{dossiers.length}</b>
        </button>
        <button
          className={tab === "relationships" ? "active" : ""}
          onClick={() => setTab("relationships")}
        >
          人物关系 <b>{relationshipItems.length}</b>
        </button>
        <button
          className={tab === "history" ? "active" : ""}
          onClick={() => setTab("history")}
        >
          历史记录 <b>{historyItems.length}</b>
        </button>
      </div>
      <div className="setting-overview-heading">
        <div>
          <span>
            {tab === "people"
              ? "一人一份总档案，独立设定收在档案内部"
              : tab === "relationships"
                ? "关系单独管理，不混入个人档案"
                : "仅供追溯，不参与正文生成"}
          </span>
          <h2>
            {tab === "people"
              ? "核心人物总档案"
              : tab === "relationships"
                ? "人物关系档案"
                : "人物历史记录"}
          </h2>
        </div>
        {tab !== "history" && <button onClick={onDiscuss}>＋ 继续讨论人物</button>}
      </div>

      {tab === "people" &&
        (dossiers.length ? (
          <div className="character-dossier-list">
            {dossiers.map(([name, facts, profile]) => {
              const confirmed = facts.filter(
                (item) => item.status === "confirmed",
              );
              const later = facts.filter((item) =>
                ["provisional", "unresolved"].includes(item.status),
              );
              return (
                <article className="character-dossier-card" key={name}>
                  <header>
                    <div>
                      <span>{name === "待归属人物" ? "需要确认归属" : "人物总档案"}</span>
                      <h3>{name}</h3>
                    </div>
                    <div className="character-dossier-actions">
                      <b>{confirmed.length} 项已确定</b>
                      {later.length > 0 && <span>{later.length} 项以后再想</span>}
                      {profile && (
                        <button onClick={() => onSelectCharacter(profile)}>
                          讨论这个人物
                        </button>
                      )}
                    </div>
                  </header>
                  {confirmed.length > 0 && (
                    <section>
                      <h4>已确定</h4>
                      {confirmed.map((item) => (
                        <details open key={item.id}>
                          <summary>{item.title}</summary>
                          <p>{item.content}</p>
                          <small>
                            {settingSourceLabel(item)} · 原话：
                            {item.sourceText || "未记录"}
                          </small>
                        </details>
                      ))}
                    </section>
                  )}
                  {later.length > 0 && (
                    <section className="character-dossier-later">
                      <h4>以后再想</h4>
                      {later.map((item) => (
                        <details key={item.id}>
                          <summary>{item.title}</summary>
                          <p>{item.content}</p>
                          <small>当前不会约束正文</small>
                        </details>
                      ))}
                    </section>
                  )}
                </article>
              );
            })}
          </div>
        ) : (
          <p className="setting-overview-empty">
            还没有人物档案。先从一个身份、爽点或人物画面开始讨论即可。
          </p>
        ))}

      {tab === "relationships" &&
        (relationshipItems.length ? (
          <div className="setting-overview-groups character-relationship-list">
            <section>
              <div>
                {relationshipItems.map((item) => (
                  <article className={`memory-${item.status}`} key={item.id}>
                    <header>
                      <span>人物关系</span>
                      <b>{memoryStatusLabels[item.status] || item.status}</b>
                    </header>
                    <h4>{item.title}</h4>
                    <p>{item.content}</p>
                    <details>
                      <summary>查看依据</summary>
                      <p>{item.sourceText || "未记录"}</p>
                    </details>
                  </article>
                ))}
              </div>
            </section>
          </div>
        ) : (
          <p className="setting-overview-empty">
            还没有独立的人物关系档案。可先讨论一对真正影响主线的人物。
          </p>
        ))}

      {tab === "history" &&
        (historyItems.length ? (
          <div className="setting-overview-groups character-relationship-list">
            <section>
              <div>
                {historyItems.map((item) => (
                  <article className={`memory-${item.status}`} key={item.id}>
                    <header>
                      <span>{inferCharacterName(item)}</span>
                      <b>历史记录</b>
                    </header>
                    <h4>{item.title}</h4>
                    <p>{item.content}</p>
                  </article>
                ))}
              </div>
            </section>
          </div>
        ) : (
          <p className="setting-overview-empty">还没有人物历史记录。</p>
        ))}
    </section>
  );
}

function SettingOverview({
  items,
  scope,
  profiles,
  onSelectCharacter,
  onDiscuss,
  guidance,
  lastCompleted,
  laterItems,
  deferredCount,
  onStartGuidance,
  onChangeGuidance,
  onDeferGuidance,
  onRestoreGuidance,
}: {
  items: MemoryItem[];
  scope: "setting" | "character";
  profiles: CharacterProfile[];
  onSelectCharacter: (profile: CharacterProfile) => void;
  onDiscuss: () => void;
  guidance: CreativeGuidance | null;
  lastCompleted: string;
  laterItems: MemoryItem[];
  deferredCount: number;
  onStartGuidance: () => void;
  onChangeGuidance: () => void;
  onDeferGuidance: () => void;
  onRestoreGuidance: () => void;
}) {
  const [tab, setTab] = useState<SettingOverviewTab>("current");
  if (scope === "character") {
    return (
      <CharacterDossierOverview
        items={items}
        profiles={profiles}
        onSelectCharacter={onSelectCharacter}
        onDiscuss={onDiscuss}
        guidance={guidance}
        lastCompleted={lastCompleted}
        laterItems={laterItems}
        deferredCount={deferredCount}
        onStartGuidance={onStartGuidance}
        onChangeGuidance={onChangeGuidance}
        onDeferGuidance={onDeferGuidance}
        onRestoreGuidance={onRestoreGuidance}
      />
    );
  }
  const scopedItems =
    items;
  const activeGroups = settingOverviewGroups;
  const current = scopedItems.filter((item) => item.status === "confirmed");
  const later = scopedItems.filter((item) =>
    ["provisional", "unresolved"].includes(item.status),
  );
  const history = scopedItems.filter((item) =>
    ["rejected", "deprecated"].includes(item.status),
  );
  const visible =
    tab === "current" ? current : tab === "later" ? later : history;
  const quickSummary = activeGroups
    .map((group) => ({
      group,
      item: current.find((item) =>
        group.categories.some((category) => category === item.category),
      ),
    }))
    .filter(
      (entry): entry is { group: (typeof settingOverviewGroups)[number]; item: MemoryItem } =>
        Boolean(entry.item),
    )
    .slice(0, 6);

  return (
    <section className="setting-overview">
      <CreativeGuidanceCard
        guidance={guidance}
        lastCompleted={lastCompleted}
        laterItems={laterItems}
        deferredCount={deferredCount}
        onStart={onStartGuidance}
        onChange={onChangeGuidance}
        onDefer={onDeferGuidance}
        onRestore={onRestoreGuidance}
      />
      <div className="setting-overview-tabs" role="tablist">
        <button
          className={tab === "current" ? "active" : ""}
          onClick={() => setTab("current")}
        >
          当前设定 <b>{current.length}</b>
        </button>
        <button
          className={tab === "later" ? "active" : ""}
          onClick={() => setTab("later")}
        >
          以后再想 <b>{later.length}</b>
        </button>
        <button
          className={tab === "history" ? "active" : ""}
          onClick={() => setTab("history")}
        >
          历史记录 <b>{history.length}</b>
        </button>
      </div>

      {tab === "current" && (
        <section className="setting-quick-summary">
          <header>
            <div>
              <span>只读取已经由你确认的内容</span>
              <h2>30秒了解本书</h2>
            </div>
            <b>正文只受这里约束</b>
          </header>
          {quickSummary.length ? (
            <div>
              {quickSummary.map(({ group, item }) => (
                <article key={`${group.id}-${item.id}`}>
                  <span>{group.label}</span>
                  <p>{item.content}</p>
                </article>
              ))}
            </div>
          ) : (
            <p className="setting-overview-empty">
              还没有已经确认的设定。可以先讨论，再在本轮变更清单中逐条确认。
            </p>
          )}
        </section>
      )}

      <div className="setting-overview-heading">
        <div>
          <span>
            {tab === "current"
              ? "这些内容是当前唯一有效版本"
              : tab === "later"
                ? "保留方向，但现在不要求想清楚"
                : "仅供追溯，不参与正文生成"}
          </span>
          <h2>
            {tab === "current"
              ? "完整有效设定"
              : tab === "later"
                ? "留到合适阶段再决定"
                : "被否决或替换的旧内容"}
          </h2>
        </div>
        {tab !== "history" && (
          <button onClick={onDiscuss}>＋ 继续补充设定</button>
        )}
      </div>

      {visible.length ? (
        <div className="setting-overview-groups">
          {activeGroups.map((group) => {
            const groupedItems = visible.filter((item) =>
              group.categories.some((category) => category === item.category),
            );
            if (!groupedItems.length) return null;
            return (
              <section key={group.id}>
                <header>
                  <h3>{group.label}</h3>
                  <span>{groupedItems.length} 项</span>
                </header>
                <div>
                  {groupedItems.map((item) => (
                    <article className={`memory-${item.status}`} key={item.id}>
                      <header>
                        <span>
                          {memoryCategoryLabels[item.category] || item.category}
                        </span>
                        <b>{memoryStatusLabels[item.status] || item.status}</b>
                      </header>
                      <h4>{item.title}</h4>
                      <p>{item.content}</p>
                      <details>
                        <summary>查看依据</summary>
                        <div>
                          <b>{settingSourceLabel(item)}</b>
                          {item.sourceText && <p>原始依据：{item.sourceText}</p>}
                          {item.reason && <p>整理说明：{item.reason}</p>}
                          <small>
                            最后更新：{item.updatedAt.slice(0, 10) || "未记录"}
                          </small>
                        </div>
                      </details>
                    </article>
                  ))}
                </div>
              </section>
            );
          })}
        </div>
      ) : (
        <p className="setting-overview-empty">这个区域目前没有内容。</p>
      )}
    </section>
  );
}

function SettingDialogueWorkspace({
  module,
  project,
  guidance,
  lastCompleted,
  laterItems,
  deferredCount,
  onNavigate,
  onChangeGuidance,
  onDeferGuidance,
  onRestoreGuidance,
}: {
  module: "setting" | "character";
  project: Project;
  guidance: CreativeGuidance | null;
  lastCompleted: string;
  laterItems: MemoryItem[];
  deferredCount: number;
  onNavigate: (module: (typeof stages)[number][0]) => void;
  onChangeGuidance: () => void;
  onDeferGuidance: () => void;
  onRestoreGuidance: () => void;
}) {
  const [workspaceMode, setWorkspaceMode] = useState<"overview" | "dialogue">(
    "overview",
  );
  const [overviewItems, setOverviewItems] = useState<MemoryItem[]>([]);
  const [profiles, setProfiles] = useState<CharacterProfile[]>([]);
  const [newCharacterName, setNewCharacterName] = useState("");
  const [newCharacterRole, setNewCharacterRole] =
    useState<CharacterProfile["role"]>("character");
  const [section, setSection] = useState<string>(
    module === "character" ? "" : "premise",
  );
  const [session, setSession] = useState<SettingSession | null>(null);
  const [text, setText] = useState("");
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const [draftEdits, setDraftEdits] = useState<
    Record<string, { title: string; content: string }>
  >({});
  const [candidateFeedback, setCandidateFeedback] = useState<
    Record<string, string>
  >({});
  const [candidateEdits, setCandidateEdits] = useState<Record<string, string>>(
    {},
  );
  const [workingQuestion, setWorkingQuestion] = useState("");
  const [busy, setBusy] = useState(false);
  const [loadingSession, setLoadingSession] = useState(false);
  const [notice, setNotice] = useState("");
  const sessionRequest = useRef(0);
  const selectedProfileId = section.startsWith("character_profile__")
    ? section.slice("character_profile__".length)
    : "";
  const selectedProfile = profiles.find(
    (profile) => profile.id === selectedProfileId,
  );
  const config =
    module === "character"
      ? {
          id: section,
          glyph: "人",
          label: selectedProfile?.name || "请选择人物",
          description: "本次对话中的人物设定只归入当前选中的人物",
          prompt: selectedProfile
            ? `现在只讨论“${selectedProfile.name}”。先说你最想补充、修改或确认的部分；提到其他人物不会自动为其建档。`
            : "请先从左侧选择一个人物，或者新增人物。",
          questions: [],
        }
      : settingSections.find((item) => item.id === section)!;

  const refreshOverview = useCallback(async () => {
    const data = await invoke<Studio>("load_studio", {
      projectId: project.id,
    });
    setOverviewItems(data.memoryItems);
    return data.memoryItems;
  }, [project.id]);

  const refresh = useCallback(
    async (selectedSection = section) => {
      if (!selectedSection) return null;
      const request = ++sessionRequest.current;
      setLoadingSession(true);
      try {
        const data = await invoke<SettingSession>("load_setting_session", {
          projectId: project.id,
          section: selectedSection,
        });
        if (request === sessionRequest.current) setSession(data);
        return data;
      } finally {
        if (request === sessionRequest.current) setLoadingSession(false);
      }
    },
    [project.id, section],
  );

  useEffect(() => {
    if (!section) return;
    refresh(section).catch((reason) => setNotice(String(reason)));
  }, [refresh, section]);

  const refreshProfiles = useCallback(async () => {
    if (module !== "character") return [];
    const rows = await invoke<CharacterProfile[]>("list_character_profiles", {
      projectId: project.id,
    });
    setProfiles(rows);
    return rows;
  }, [module, project.id]);

  useEffect(() => {
    if (module !== "character") return;
    refreshProfiles()
      .then((rows) => {
        if (!section && rows[0]) {
          setSection(`character_profile__${rows[0].id}`);
        }
      })
      .catch((reason) => setNotice(String(reason)));
  }, [module, refreshProfiles, section]);

  useEffect(() => {
    refreshOverview().catch((reason) => setNotice(String(reason)));
  }, [refreshOverview]);

  function selectSection(selected: string) {
    if (selected === section) {
      setLoadingSession(true);
      void refresh(selected).catch((reason) => setNotice(String(reason)));
      return;
    }
    sessionRequest.current += 1;
    setSession(null);
    setLoadingSession(true);
    setText("");
    setAnswers({});
    setDraftEdits({});
    setCandidateFeedback({});
    setCandidateEdits({});
    setNotice("");
    setSection(selected);
  }

  function selectCharacter(profile: CharacterProfile) {
    selectSection(`character_profile__${profile.id}`);
    setWorkspaceMode("dialogue");
  }

  async function createCharacter() {
    if (!newCharacterName.trim()) return;
    setBusy(true);
    setNotice("");
    try {
      const profile = await invoke<CharacterProfile>(
        "create_character_profile",
        {
          projectId: project.id,
          name: newCharacterName.trim(),
          role: newCharacterRole,
        },
      );
      await refreshProfiles();
      setNewCharacterName("");
      setNewCharacterRole("character");
      selectCharacter(profile);
      setNotice(`已建立“${profile.name}”人物档案；还没有写入任何正式设定`);
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function send(e: React.FormEvent) {
    e.preventDefault();
    if (!session || session.status !== "active") return;
    const submittedAnswers = questions
      .filter((question) => question.status === "open")
      .filter((question) => answers[question.id]?.trim())
      .map((question) => ({
        questionId: question.id,
        answer: answers[question.id].trim(),
      }));
    if (!submittedAnswers.length && !text.trim()) return;
    setBusy(true);
    setNotice("");
    try {
      await invoke<SettingTurn>("generate_setting_turn", {
        projectId: project.id,
        section,
        answers: submittedAnswers,
        content: text.trim(),
      });
      setText("");
      setAnswers({});
      await refresh();
    } catch (reason) {
      setNotice(String(reason));
      await refresh();
    } finally {
      setBusy(false);
    }
  }

  async function changeMemory(id: string, status: string) {
    await invoke("update_memory_status", {
      projectId: project.id,
      memoryId: id,
      status,
    });
    await Promise.all([refresh(), refreshOverview()]);
  }

  async function questionAction(question: SettingQuestion, action: string) {
    const data = await invoke<SettingSession>(
      "update_setting_question_status",
      {
        projectId: project.id,
        section,
        questionId: question.id,
        action,
      },
    );
    setSession(data);
    if (action === "clarify") {
      setAnswers((current) => ({
        ...current,
        [question.id]: question.authorAnswer,
      }));
    }
  }

  async function rephraseQuestion(question: SettingQuestion) {
    setWorkingQuestion(question.id);
    setNotice("");
    try {
      setSession(
        await invoke<SettingSession>("rephrase_setting_question", {
          projectId: project.id,
          section,
          questionId: question.id,
        }),
      );
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setWorkingQuestion("");
    }
  }

  async function guideQuestion(question: SettingQuestion) {
    setWorkingQuestion(question.id);
    setNotice("");
    try {
      setSession(
        await invoke<SettingSession>("guide_setting_question", {
          projectId: project.id,
          section,
          questionId: question.id,
        }),
      );
      setNotice(
        question.guidanceLevel > 0
          ? "问题又缩小了一步；只凭直觉回答也可以"
          : "AI已从一个更具体的小问题开始引导，不需要一次想完整",
      );
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setWorkingQuestion("");
    }
  }

  async function generateCandidates(question: SettingQuestion) {
    setWorkingQuestion(question.id);
    setNotice("");
    try {
      setSession(
        await invoke<SettingSession>("generate_setting_candidates", {
          projectId: project.id,
          section,
          questionId: question.id,
          feedback: candidateFeedback[question.id] || "",
        }),
      );
      setCandidateFeedback((current) => ({ ...current, [question.id]: "" }));
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setWorkingQuestion("");
    }
  }

  async function adoptCandidate(
    candidate: SettingCandidateData,
    includeModification = false,
  ) {
    setSession(
      await invoke<SettingSession>("adopt_setting_candidate", {
        projectId: project.id,
        section,
        candidateId: candidate.id,
        modification: includeModification
          ? candidateEdits[candidate.id] || ""
          : "",
      }),
    );
    setNotice("方案已进入等待确认；确认理解正确后才算解决这个问题");
  }

  async function dismissCandidates(question: SettingQuestion) {
    setSession(
      await invoke<SettingSession>("dismiss_setting_candidates", {
        projectId: project.id,
        section,
        questionId: question.id,
        feedback: candidateFeedback[question.id] || "作者决定自己回答",
      }),
    );
    setNotice("这一批方案已否决，可以直接写下自己的答案");
  }

  async function beginReview() {
    setSession(
      await invoke<SettingSession>("finish_setting_session", {
        projectId: project.id,
        section,
      }),
    );
    setNotice("已进入集中审阅；草稿尚未写入正式设定");
  }

  async function addSetting() {
    setSession(
      await invoke<SettingSession>("start_setting_supplement", {
        projectId: project.id,
        section,
      }),
    );
    setAnswers({});
    setNotice("已开启一段新的补充对话；新增内容会先检查与原设定的冲突");
  }

  async function resumeDiscussion(prefill = "") {
    setSession(
      await invoke<SettingSession>("resume_setting_session", {
        projectId: project.id,
        section,
      }),
    );
    setText(prefill);
    setNotice("已返回讨论，审阅草稿不会丢失");
  }

  async function confirmAllDrafts() {
    setSession(
      await invoke<SettingSession>("confirm_setting_drafts", {
        projectId: project.id,
        section,
      }),
    );
    setNotice("无冲突的暂定项已标为确认；未决和冲突项保持原状态");
  }

  async function saveDraft(item: SettingDraft, status = item.status) {
    const edit = draftEdits[item.id] || {
      title: item.title,
      content: item.content,
    };
    try {
      await invoke("update_setting_draft", {
        projectId: project.id,
        draftId: item.id,
        title: edit.title,
        content: edit.content,
        status,
      });
      setDraftEdits((current) => {
        const next = { ...current };
        delete next[item.id];
        return next;
      });
      await refresh();
    } catch (reason) {
      setNotice(String(reason));
    }
  }

  async function resolveConflict(item: SettingDraft, action: string) {
    await invoke("resolve_setting_conflict", {
      projectId: project.id,
      draftId: item.id,
      action,
    });
    await refresh();
  }

  async function finalizeReview() {
    try {
      const finalized = await invoke<SettingSession>(
        "finalize_setting_session",
        {
          projectId: project.id,
          section,
        },
      );
      setSession(finalized);
      await refreshOverview();
      setNotice("本部分已完成归档；以后可以通过“新增设定”继续补充");
    } catch (reason) {
      setNotice(String(reason));
    }
  }

  const turn = session?.lastTurn;
  const questions = session?.questions || [];
  const activeQuestions = questions.filter((question) =>
    ["open", "pending_confirmation"].includes(question.status),
  );
  const closedQuestions = questions.filter((question) =>
    ["resolved", "deferred", "later"].includes(question.status),
  );
  const percent = session
    ? Math.min(100, (session.roundCount / session.roundLimit) * 100)
    : 0;
  const hasResponse =
    Boolean(text.trim()) ||
    Object.values(answers).some((value) => value.trim());
  return (
    <section className="setting-dialogue-workspace">
      <header>
        <div>
          <p className="eyebrow">
            {project.title} · {module === "character" ? "人物共创与确认" : "当前设定唯一入口"}
          </p>
          <h1>{module === "character" ? "人物与关系" : "故事设定"}</h1>
          <span>
            {module === "character"
              ? "从一个人物、爽点或关系开始；AI负责引导和整理，只有你确认的内容才进入正式档案。"
              : "默认只看当前有效版本；旧方案仍可追溯，但不会参与正文生成。"}
          </span>
        </div>
        <div className="setting-workspace-switch">
          <button
            className={workspaceMode === "overview" ? "active" : ""}
            onClick={() => setWorkspaceMode("overview")}
          >
            {module === "character" ? "人物总览" : "设定总览"}
          </button>
          <button
            className={workspaceMode === "dialogue" ? "active" : ""}
            onClick={() => setWorkspaceMode("dialogue")}
          >
            继续讨论
          </button>
        </div>
      </header>
      {workspaceMode === "overview" ? (
        <SettingOverview
          items={overviewItems}
          scope={module}
          profiles={profiles}
          onSelectCharacter={selectCharacter}
          onDiscuss={() => setWorkspaceMode("dialogue")}
          guidance={guidance}
          lastCompleted={lastCompleted}
          laterItems={laterItems}
          deferredCount={deferredCount}
          onStartGuidance={() => {
            if (!guidance) return;
            if (guidance.module === module) {
              if (module === "character") {
                if (profiles[0]) selectCharacter(profiles[0]);
                else {
                  setWorkspaceMode("overview");
                  setNotice("先新增一个人物，再开始属于他的独立讨论");
                }
              }
              else if (guidance.id === "core_rules") selectSection("rules");
              else selectSection("premise");
              if (module !== "character") setWorkspaceMode("dialogue");
            } else onNavigate(guidance.module);
          }}
          onChangeGuidance={onChangeGuidance}
          onDeferGuidance={onDeferGuidance}
          onRestoreGuidance={onRestoreGuidance}
        />
      ) : (
      <div className="setting-dialogue-layout">
        <aside className="setting-section-nav">
          <strong>{module === "character" ? "选择人物" : "设定分区"}</strong>
          {module === "character" ? (
            <>
              {profiles.map((profile) => (
                <button
                  className={selectedProfileId === profile.id ? "active" : ""}
                  onClick={() => selectCharacter(profile)}
                  key={profile.id}
                >
                  <i>{profile.role === "protagonist" ? "主" : profile.role === "opponent" ? "敌" : "人"}</i>
                  <span>
                    <b>{profile.name}</b>
                    <small>
                      {profile.role === "protagonist"
                        ? "主角"
                        : profile.role === "opponent"
                          ? "对立人物"
                          : profile.role === "supporting"
                            ? "重要同伴"
                            : "其他人物"}
                    </small>
                  </span>
                </button>
              ))}
              <div className="character-create-box">
                <b>新增人物</b>
                <input
                  value={newCharacterName}
                  onChange={(event) => setNewCharacterName(event.target.value)}
                  placeholder="姓名或暂定称呼"
                />
                <select
                  value={newCharacterRole}
                  onChange={(event) =>
                    setNewCharacterRole(
                      event.target.value as CharacterProfile["role"],
                    )
                  }
                >
                  <option value="character">其他人物</option>
                  <option value="supporting">重要同伴</option>
                  <option value="opponent">对立人物</option>
                  <option value="protagonist">主角</option>
                </select>
                <button
                  className="primary"
                  disabled={busy || !newCharacterName.trim()}
                  onClick={createCharacter}
                >
                  建立并开始讨论
                </button>
              </div>
            </>
          ) : (
            settingSections.map((item) => (
              <button
                className={section === item.id ? "active" : ""}
                onClick={() => selectSection(item.id)}
                key={item.id}
              >
                <i>{item.glyph}</i>
                <span>
                  <b>{item.label}</b>
                  <small>{item.description}</small>
                </span>
              </button>
            ))
          )}
          <div className="setting-rule-note">
            <b>讨论方式</b>
            <p>
              {module === "character"
                ? "当前对话只属于选中的人物。提到其他人不会自动建档；每轮可回答多个问题。"
                : "每轮可回答多个问题。未回答项会保留；你可随时点击“完成本部分”集中审阅。"}
            </p>
          </div>
        </aside>
        <main className="setting-conversation">
          <header>
            <div>
              <span>第 {session?.sessionNo || 1} 次会话</span>
              <h2>{config.label}</h2>
            </div>
            <div className="setting-rounds">
              <b>
                {session?.roundCount || 0} / {session?.roundLimit || 8} 轮
              </b>
              <i>
                <span style={{ width: `${percent}%` }} />
              </i>
            </div>
          </header>
          <div className="setting-chat">
            {!session?.messages.length && session?.status === "active" && (
              <article className="setting-ai-message">
                <i>AI</i>
                <div>
                  <b>{module === "character" ? "人物编辑" : "设定编辑"}</b>
                  <p>{config.prompt}</p>
                </div>
              </article>
            )}
            {session?.messages.slice(-10).map((message) => (
              <article
                className={
                  message.role === "user"
                    ? "setting-author-message"
                    : "setting-ai-message"
                }
                key={message.id}
              >
                {message.role === "assistant" && <i>AI</i>}
                <div>
                  <b>
                    {message.role === "user"
                      ? "你"
                      : module === "character"
                        ? "人物编辑"
                        : "设定编辑"}
                  </b>
                  <p>{message.content}</p>
                </div>
              </article>
            ))}
            {turn?.memoryOps?.length ? (
              <section className="setting-extracted">
                <b>本轮已加入会话草稿</b>
                {turn.memoryOps.map((item) => (
                  <article key={item.id}>
                    <span>
                      {memoryStatusLabels[item.status] || item.status}
                    </span>
                    <div>
                      <b>{item.title}</b>
                      <p>{item.content}</p>
                    </div>
                  </article>
                ))}
              </section>
            ) : null}
            {turn?.conflicts?.length ? (
              <section className="setting-conflict-alert">
                <b>发现 {turn.conflicts.length} 处可能冲突</b>
                {turn.conflicts.map((conflict, index) => (
                  <article key={`${conflict.existingItemId}-${index}`}>
                    <strong>{conflict.description}</strong>
                    <p>{conflict.impact}</p>
                  </article>
                ))}
                <span>
                  你可以说明保留哪一方、补充共存条件，或者直接回答“请给我解决方案”。
                </span>
              </section>
            ) : null}
            {session?.status === "completed" ? (
              <section className="setting-completed">
                <b>本部分已经由作者审阅并归档</b>
                <p>
                  {module === "character" ? "正式人物档案" : "正式设定"}
                  显示在右侧。后续增加内容时，会先与这些内容检查冲突。
                </p>
                <button onClick={addSetting}>
                  ＋ {module === "character" ? "新增人物内容" : "新增设定"}
                </button>
              </section>
            ) : session?.status === "review" ? (
              <section className="setting-review">
                <header>
                  <div>
                    <span>集中审阅</span>
                    <h3>确认本部分提取出的全部内容</h3>
                    <p>
                      逐条选择去向。只有“已确定”会约束正文；想不清的内容可以安全地留到以后。
                    </p>
                  </div>
                  <div>
                    <button onClick={() => resumeDiscussion()}>返回讨论</button>
                    <button onClick={confirmAllDrafts}>确认全部无冲突项</button>
                  </div>
                </header>
                <div className="setting-review-list">
                  {session.draftItems.length ? (
                    session.draftItems.map((item) => {
                      const edit = draftEdits[item.id] || {
                        title: item.title,
                        content: item.content,
                      };
                      return (
                        <article key={item.id}>
                          <header>
                            <span>
                              {memoryCategoryLabels[item.category] ||
                                item.category}
                            </span>
                            <select
                              value={item.status}
                              onChange={(e) => saveDraft(item, e.target.value)}
                            >
                              <option value="confirmed">已确定</option>
                              <option value="provisional">以后再想</option>
                              <option value="unresolved">以后再想（有冲突）</option>
                              <option value="rejected">不采用</option>
                            </select>
                          </header>
                          <input
                            value={edit.title}
                            onChange={(e) =>
                              setDraftEdits((current) => ({
                                ...current,
                                [item.id]: { ...edit, title: e.target.value },
                              }))
                            }
                          />
                          <textarea
                            rows={3}
                            value={edit.content}
                            onChange={(e) =>
                              setDraftEdits((current) => ({
                                ...current,
                                [item.id]: { ...edit, content: e.target.value },
                              }))
                            }
                          />
                          <footer>
                            <small>
                              依据：{item.sourceText || "作者本轮表达"}
                            </small>
                            <button onClick={() => saveDraft(item)}>
                              保存修改
                            </button>
                          </footer>
                          {item.conflicts.some(
                            (conflict) => !conflict.resolution,
                          ) && (
                            <section className="setting-review-conflict">
                              <b>与正式设定冲突</b>
                              {item.conflicts
                                .filter((conflict) => !conflict.resolution)
                                .map((conflict, index) => (
                                  <p key={index}>
                                    {conflict.existingTitle && (
                                      <strong>
                                        {conflict.existingTitle}：
                                      </strong>
                                    )}
                                    {conflict.description}。{conflict.impact}
                                  </p>
                                ))}
                              <div>
                                <button
                                  onClick={() =>
                                    resolveConflict(item, "keep_old")
                                  }
                                >
                                  保留旧设定
                                </button>
                                <button
                                  onClick={() =>
                                    resolveConflict(item, "use_new")
                                  }
                                >
                                  采用新设定
                                </button>
                                <button
                                  onClick={() => resolveConflict(item, "defer")}
                                >
                                  暂不处理
                                </button>
                                <button
                                  onClick={() =>
                                    resumeDiscussion(
                                      `请帮我分析“${item.title}”与原有设定的矛盾，并给出2到3个能保留双方核心意图的解决方案。`,
                                    )
                                  }
                                >
                                  返回讨论找方案
                                </button>
                              </div>
                            </section>
                          )}
                        </article>
                      );
                    })
                  ) : (
                    <div className="no-facts">
                      还没有提取到
                      {module === "character" ? "人物内容" : "设定"}
                      ，可以返回讨论继续补充。
                    </div>
                  )}
                </div>
                <footer>
                  <span>
                    点击后会把当前状态写入正式设定库，并保留所有未决与否决记录。
                  </span>
                  <button className="primary" onClick={finalizeReview}>
                    确认审阅并完成本部分
                  </button>
                </footer>
              </section>
            ) : (
              <section className="setting-question-board">
                <header>
                  <div>
                    <span>从你已经想到的地方往前走</span>
                    <h3>没想法时，AI 会把问题一步一步变简单</h3>
                  </div>
                  <b>
                    {loadingSession
                      ? "正在载入人物会话…"
                      : `${activeQuestions.length} 项待处理`}
                  </b>
                </header>
                {loadingSession && (
                  <div className="no-facts">正在读取这个人物已有的讨论与档案…</div>
                )}
                {!loadingSession && turn?.sectionReady && (
                  <div className="setting-ready-note">
                    <b>AI认为核心信息已经足够</b>
                    <span>
                      {turn.readyReason || "可以集中审阅，也可以继续补充。"}
                    </span>
                  </div>
                )}
                {!loadingSession && <div className="setting-question-list">
                  {activeQuestions.map((question, index) => {
                    const options = question.candidates.filter(
                      (candidate) => candidate.status === "active",
                    );
                    if (question.status === "pending_confirmation") {
                      return (
                        <article
                          className="setting-question-confirmation"
                          key={question.id}
                        >
                          <i>✓</i>
                          <div>
                            <span>等待你的确认</span>
                            <h3>{question.question}</h3>
                            <blockquote>
                              <b>你的原回答</b>
                              <p>{question.authorAnswer}</p>
                            </blockquote>
                            <blockquote className="ai-understanding">
                              <b>AI 的理解</b>
                              <p>
                                {question.aiUnderstanding ||
                                  "正在等待AI整理本次回答"}
                              </p>
                            </blockquote>
                            <footer>
                              <button
                                onClick={() =>
                                  questionAction(question, "confirm")
                                }
                              >
                                理解正确
                              </button>
                              <button
                                onClick={() =>
                                  questionAction(question, "clarify")
                                }
                              >
                                理解有偏差，继续修改
                              </button>
                            </footer>
                          </div>
                        </article>
                      );
                    }
                    return (
                      <article key={question.id}>
                        <i>{index + 1}</i>
                        <div>
                          {question.guidanceLevel > 0 && (
                            <span className="setting-guidance-step">
                              引导第 {question.guidanceLevel} 步 ·
                              现在只需要回答这个小问题
                            </span>
                          )}
                          <h3>{question.question}</h3>
                          <p>{question.reason}</p>
                          <div className="setting-answer-hint">
                            <b>可以怎么回答</b>
                            <span>{question.answerHint}</span>
                          </div>
                          {options.length ? (
                            <section className="setting-option-workbench">
                              <header>
                                <b>AI 提供的第 {options[0].batchNo} 批方案</b>
                                <span>不满意可以说明原因后换一批</span>
                              </header>
                              {options.map((candidate) => (
                                <article key={candidate.id}>
                                  <h4>{candidate.title}</h4>
                                  <p>{candidate.content}</p>
                                  <small>{candidate.impact}</small>
                                  <footer>
                                    <button
                                      onClick={() => adoptCandidate(candidate)}
                                    >
                                      采用这个方案
                                    </button>
                                  </footer>
                                  <div>
                                    <input
                                      value={candidateEdits[candidate.id] || ""}
                                      onChange={(e) =>
                                        setCandidateEdits((current) => ({
                                          ...current,
                                          [candidate.id]: e.target.value,
                                        }))
                                      }
                                      placeholder="喜欢大方向但想修改，可以写在这里"
                                    />
                                    <button
                                      disabled={
                                        !candidateEdits[candidate.id]?.trim()
                                      }
                                      onClick={() =>
                                        adoptCandidate(candidate, true)
                                      }
                                    >
                                      按我的修改采用
                                    </button>
                                  </div>
                                </article>
                              ))}
                              <div className="setting-option-actions">
                                <textarea
                                  rows={2}
                                  value={candidateFeedback[question.id] || ""}
                                  onChange={(e) =>
                                    setCandidateFeedback((current) => ({
                                      ...current,
                                      [question.id]: e.target.value,
                                    }))
                                  }
                                  placeholder="这些方案哪里不合适？写得越具体，下一批越准确"
                                />
                                <button
                                  disabled={workingQuestion === question.id}
                                  onClick={() => generateCandidates(question)}
                                >
                                  {workingQuestion === question.id
                                    ? "正在重新生成……"
                                    : "换一批"}
                                </button>
                                <button
                                  onClick={() => dismissCandidates(question)}
                                >
                                  都不喜欢，我自己回答
                                </button>
                              </div>
                            </section>
                          ) : (
                            <>
                              <textarea
                                rows={2}
                                value={answers[question.id] || ""}
                                onChange={(e) =>
                                  setAnswers((current) => ({
                                    ...current,
                                    [question.id]: e.target.value,
                                  }))
                                }
                                placeholder="用自己的话回答，不需要写得专业"
                              />
                              <footer>
                                <button
                                  onClick={() =>
                                    questionAction(question, "defer")
                                  }
                                >
                                  暂时跳过
                                </button>
                                {question.guidanceLevel < 2 && (
                                  <button
                                    disabled={workingQuestion === question.id}
                                    onClick={() => guideQuestion(question)}
                                  >
                                    {workingQuestion === question.id
                                      ? "正在拆小问题……"
                                      : question.guidanceLevel === 0
                                        ? "我没想法，带我一步步想"
                                        : "还是没想法，再简单一点"}
                                  </button>
                                )}
                                <button
                                  disabled={workingQuestion === question.id}
                                  onClick={() => generateCandidates(question)}
                                >
                                  {workingQuestion === question.id
                                    ? "正在生成……"
                                    : question.guidanceLevel > 0
                                      ? "看几个启发方向"
                                      : "请 AI 给方案"}
                                </button>
                                <button
                                  disabled={workingQuestion === question.id}
                                  onClick={() => rephraseQuestion(question)}
                                >
                                  换个说法
                                </button>
                              </footer>
                            </>
                          )}
                        </div>
                      </article>
                    );
                  })}
                </div>}
                {closedQuestions.length > 0 && (
                  <details className="setting-closed-questions">
                    <summary>
                      已处理或留到以后 {closedQuestions.length} 项
                    </summary>
                    {closedQuestions.map((question) => (
                      <article key={question.id}>
                        <div>
                          <b>{question.question}</b>
                          <span>
                            {question.status === "resolved"
                              ? `已解决：${question.aiUnderstanding || question.authorAnswer}`
                              : question.status === "later"
                                ? `自动延后：${question.reason}`
                                : "作者暂时跳过"}
                          </span>
                        </div>
                        <button
                          onClick={() => questionAction(question, "reopen")}
                        >
                          重新讨论
                        </button>
                      </article>
                    ))}
                  </details>
                )}
              </section>
            )}
          </div>
          {session?.status === "active" && (
            <form className="setting-composer" onSubmit={send}>
              <textarea
                rows={3}
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="还有清单之外的想法，可以写在这里……"
              />
              <footer>
                <span>
                  未回答的问题会保留到下一轮，不会因为本轮跳过而丢失。
                </span>
                <div>
                  <button type="button" onClick={beginReview}>
                    完成本部分
                  </button>
                  <button className="primary" disabled={busy || !hasResponse}>
                    {busy ? "正在整理……" : "提交本轮回答"}
                  </button>
                </div>
              </footer>
            </form>
          )}
          {notice && <p className="setting-notice">{notice}</p>}
        </main>
        <aside className="setting-memory-panel">
          <header>
            <div>
              <span>这里只显示仍然有效的内容</span>
              <h2>
                {module === "character" ? "相关人物设定条目" : "本分区设定"}
              </h2>
            </div>
            <b>
              {loadingSession
                ? "载入中"
                : `${session?.memoryItems.filter((item) =>
                    ["confirmed", "provisional", "unresolved"].includes(
                      item.status,
                    ),
                  ).length || 0} 项`}
            </b>
          </header>
          {session?.draftItems.length ? (
            <div className="setting-draft-count">
              <b>{session.draftItems.length} 项会话草稿</b>
              <span>
                {session.status === "review" ? "正在审阅" : "尚未正式归档"}
              </span>
            </div>
          ) : null}
          <div className="setting-memory-list">
            {session?.memoryItems.some((item) =>
              ["confirmed", "provisional", "unresolved"].includes(
                item.status,
              ),
            ) ? (
              session.memoryItems
                .filter((item) =>
                  ["confirmed", "provisional", "unresolved"].includes(
                    item.status,
                  ),
                )
                .map((item) => (
                <article className={`memory-${item.status}`} key={item.id}>
                  <header>
                    <span>
                      {memoryCategoryLabels[item.category] || item.category}
                    </span>
                    <select
                      value={item.status}
                      onChange={(e) => changeMemory(item.id, e.target.value)}
                    >
                      <option value="confirmed">已确定</option>
                      <option value="provisional">以后再想</option>
                      <option value="unresolved">以后再想（有冲突）</option>
                      <option value="deprecated">移入历史记录</option>
                    </select>
                  </header>
                  <h3>{item.title}</h3>
                  <p>{item.content}</p>
                  <small>原话：{item.sourceText || "未记录"}</small>
                </article>
              ))
            ) : (
              <div className="no-facts">
                本分区还没有
                {module === "character" ? "正式人物内容" : "正式设定"}
                。会话草稿需要集中审阅后才会进入这里。
              </div>
            )}
          </div>
        </aside>
      </div>
      )}
    </section>
  );
}

const moduleConfig: Record<
  string,
  {
    title: string;
    description: string;
    kind: string;
    newTitle: string;
    placeholder: string;
    action: string;
    templates: string[];
  }
> = {
  setting: {
    title: "故事设定库",
    description: "管理类型承诺、主题问题、世界边界、特殊规则和结局方向。",
    kind: "setting",
    newTitle: "新设定",
    placeholder: "记录设定内容、边界、代价，以及它会影响哪些人物和剧情……",
    action: "推演设定",
    templates: [
      "一句话故事与类型承诺",
      "世界权力与资源",
      "特殊能力规则",
      "主题与结局方向",
    ],
  },
  character: {
    title: "人物与关系",
    description: "让人物拥有目标、秘密、底线、错误信念与无法回避的选择。",
    kind: "character",
    newTitle: "新人物",
    placeholder: "表层目标、深层需要、恐惧、底线、秘密、资源、弱点、人物弧光……",
    action: "深化人物",
    templates: ["主角人物档案", "对立力量档案", "核心关系变化", "人物弧光"],
  },
  outline: {
    title: "结构大纲",
    description: "从全书、分卷、章节到场景，管理选择、代价和因果。",
    kind: "outline",
    newTitle: "新大纲",
    placeholder: "目标 → 阻力 → 选择 → 代价 → 下一事件……",
    action: "生成结构方案",
    templates: ["全书骨架", "第一卷大纲", "章节大纲", "场景节拍"],
  },
  continuity: {
    title: "伏笔、时间线与知识权限",
    description: "跟踪时间地点、人物状态、读者认知、伏笔与世界规则。",
    kind: "continuity",
    newTitle: "新连续性记录",
    placeholder:
      "时间、地点、涉及人物、客观真相、人物知道什么、读者知道什么、伏笔状态……",
    action: "检查连续性",
    templates: ["全书时间线", "伏笔清单", "人物知识状态", "设定冲突报告"],
  },
  drafting: {
    title: "正文写作",
    description: "按章节和场景写作，保留初稿、修订稿和作者确认稿。",
    kind: "chapter",
    newTitle: "第 1 章",
    placeholder:
      "在这里写正文，或向 AI 描述本章视角、目标、阻力、转折与章末变化……",
    action: "续写或生成正文",
    templates: ["章节初稿", "关键场景", "对话重写", "章末牵引"],
  },
  voice: {
    title: "作者声音",
    description:
      "从你的自有样文中提取值得保留的作者性，并分开记录需要提升的习惯。",
    kind: "voice",
    newTitle: "作者样文",
    placeholder: "粘贴你的旧作，或使用下方按钮导入 TXT / Markdown 文件……",
    action: "提取作者声音",
    templates: ["作者身份画像", "作品文风指南", "写作提升清单", "人物语言区分"],
  },
  editing: {
    title: "编辑审校与去 AI 感",
    description: "先诊断结构、人物、节奏和模板感，再选择修订强度。",
    kind: "review",
    newTitle: "审校报告",
    placeholder: "粘贴需要诊断的章节，或写下希望重点检查的问题……",
    action: "开始审校",
    templates: ["全章诊断", "去 AI 感修订", "逻辑与因果检查", "视角与文风检查"],
  },
};

const artifactWorkflow: Record<
  string,
  { now: string; enough: string; later: string }
> = {
  outline: {
    now: "先建立全书骨架，再按需要展开到分卷、章节和场景；每个节点都关联真正参与选择的人物。",
    enough: "当前层只要说清目标、阻力、关键选择、代价和它怎样引发下一事件。",
    later: "章节数量、逐场战斗和精确伏笔落点可以等写到对应层级再决定。",
  },
  voice: {
    now: "上传你自己写过且有权使用的样文，先分开识别作者性、可提升习惯和叙事问题。",
    enough: "第一版只需确认叙事视角、语言密度、节奏、对话倾向和明确不要的AI模板感。",
    later: "文风会在真实章节中继续校准，不需要一次定义永久规则。",
  },
  drafting: {
    now: "选择当前大纲节点和参与人物，只写一个目标明确、发生变化的章节或场景。",
    enough: "写前明确视角、目标、阻力、策略、转折与代价；写后生成连续性记录。",
    later: "后续章节、完整伏笔网和终章细节不需要现在同时完成。",
  },
  continuity: {
    now: "从已经写出的章节提取时间、人物状态、知识权限和伏笔，再由作者确认。",
    enough: "只记录正文已经发生的事实、未回收伏笔和下一章必须承接的状态。",
    later: "尚未写进正文的未来事件不要提前填满。",
  },
  editing: {
    now: "先选择一个正文版本做诊断，再决定是否生成修改稿；诊断和改写保持分离。",
    enough: "优先解决结构、人物动机和场景功能，再处理文风与字句。",
    later: "L4重构只产生方案；作者确认前不改变原章节。",
  },
};

const artifactAssistOptions: Record<string, string[]> = {
  outline: [
    "我只有零散想法。先整理我已经确定的内容，再只问当前层真正缺失的问题，不要展开下一层。",
    "检查这个节点中各人物的目标、选择、代价和关系变化，指出因果断点。",
  ],
  voice: [
    "分析样文时分成：值得保留的作者性、可以提升的习惯、必须修正的叙事问题。",
    "先形成一份够写第一章的临时文风规则，不要追求一次定型。",
  ],
  drafting: [
    "我还没想清本章。根据选定大纲，只给2到3种场景进入方式及其风险，不要直接写全文。",
    "按视角、目标、阻力、策略、转折、代价检查当前草稿，再续写。",
  ],
  continuity: [
    "只提取选定正文已经发生的事实，不推演还没写出的未来剧情。",
    "重点检查人物知识权限、状态变化和未回收伏笔。",
  ],
  editing: [
    "先诊断，不改写；按严重程度说明位置、影响和修改方向。",
    "重点检查AI模板感：重复解释、平均句式、说明书对话和段尾升华。",
  ],
};

function readArtifactMeta(artifact: Artifact | null) {
  try {
    return artifact ? JSON.parse(artifact.metadataJson || "{}") : {};
  } catch {
    return {};
  }
}

const outlineNodeLabels: Record<string, string> = {
  book: "全书骨架",
  volume: "分卷",
  storyline: "故事线",
  chapter: "章节",
  scene: "场景",
};

function outlineNodeFromTitle(title: string) {
  if (title.includes("全书")) return "book";
  if (title.includes("卷")) return "volume";
  if (title.includes("章")) return "chapter";
  if (title.includes("场景") || title.includes("节拍")) return "scene";
  return "storyline";
}

function orderOutlineItems(items: Artifact[]) {
  const children = new Map<string, Artifact[]>();
  for (const item of items) {
    const parentId = readArtifactMeta(item).parentId || "";
    children.set(parentId, [...(children.get(parentId) || []), item]);
  }
  const ordered: Artifact[] = [];
  const visited = new Set<string>();
  function visit(parentId: string) {
    for (const item of children.get(parentId) || []) {
      if (visited.has(item.id)) continue;
      visited.add(item.id);
      ordered.push(item);
      visit(item.id);
    }
  }
  visit("");
  for (const item of items) if (!visited.has(item.id)) ordered.push(item);
  return ordered;
}

function ArtifactWorkspace({
  project,
  module,
}: {
  project: Project;
  module: Exclude<(typeof stages)[number][0], "interview">;
}) {
  const config = moduleConfig[module];
  const [items, setItems] = useState<Artifact[]>([]);
  const [current, setCurrent] = useState<Artifact | null>(null);
  const [instruction, setInstruction] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const [level, setLevel] = useState("L2 叙事优化");
  const [allItems, setAllItems] = useState<Artifact[]>([]);
  const [profiles, setProfiles] = useState<CharacterProfile[]>([]);
  const [preview, setPreview] = useState<{
    content: string;
    provider: string;
    model: string;
  } | null>(null);
  const [sourceArtifactId, setSourceArtifactId] = useState("");
  async function refresh(selectId?: string) {
    const every = await invoke<Artifact[]>("list_artifacts", {
      projectId: project.id,
      kind: null,
    });
    const filtered = every.filter((item) =>
      module === "voice"
        ? ["voice", "voice_sample"].includes(item.kind)
        : item.kind === config.kind,
    );
    const rows = module === "outline" ? orderOutlineItems(filtered) : filtered;
    setAllItems(every);
    setItems(rows);
    if (selectId) setCurrent(rows.find((item) => item.id === selectId) || null);
  }
  useEffect(() => {
    setCurrent(null);
    setInstruction("");
    setNotice("");
    setPreview(null);
    setSourceArtifactId("");
    refresh();
    invoke<CharacterProfile[]>("list_character_profiles", {
      projectId: project.id,
    })
      .then(setProfiles)
      .catch(() => setProfiles([]));
  }, [module]);
  useEffect(() => {
    if (!current?.id) return;
    const timer = window.setTimeout(() => {
      invoke<Artifact>("save_artifact", { artifact: current })
        .then(() => setNotice("已自动保存"))
        .catch(() => setNotice("自动保存失败"));
    }, 1200);
    return () => window.clearTimeout(timer);
  }, [current?.title, current?.content, current?.status, current?.metadataJson]);
  function blank(title = config.newTitle): Artifact {
    const metadata =
      module === "outline"
        ? { nodeType: outlineNodeFromTitle(title), parentId: "", characterIds: [] }
        : { characterIds: [] };
    return {
      id: "",
      projectId: project.id,
      kind: config.kind,
      title,
      content: "",
      status: config.kind === "chapter" ? "draft" : "provisional",
      metadataJson: JSON.stringify(metadata),
      updatedAt: "",
    };
  }
  function updateMetadata(patch: Record<string, unknown>) {
    setCurrent((value) =>
      value
        ? {
            ...value,
            metadataJson: JSON.stringify({ ...readArtifactMeta(value), ...patch }),
          }
        : value,
    );
  }
  async function save() {
    if (!current) return;
    const saved = await invoke<Artifact>("save_artifact", {
      artifact: current,
    });
    setCurrent(saved);
    await refresh(saved.id);
    setNotice("已保存到本机");
  }
  async function generate() {
    if (!current && !sourceArtifactId) return;
    setBusy(true);
    setNotice("");
    setPreview(null);
    try {
      const selectedSource = allItems.find((item) => item.id === sourceArtifactId);
      const metadata = readArtifactMeta(current);
      const linkedNames = profiles
        .filter((profile) => (metadata.characterIds || []).includes(profile.id))
        .map((profile) => profile.name);
      const context = allItems
        .filter(
          (item) =>
            item.status === "confirmed" ||
            item.status === "final" ||
            item.kind === "voice" ||
            (module === "voice" && item.kind === "voice_sample") ||
            (module === "continuity" && item.kind === "chapter"),
        )
        .slice(0, 40)
        .map((item) => `【${item.title}】\n${item.content}`)
        .join("\n\n");
      const request =
        module === "editing"
          ? `${level}\n${instruction || config.action}\n${level.startsWith("L4") ? "本轮只给重构方案，不改写正文。" : "本轮先诊断；如给出修改稿，必须与诊断分开。"}\n\n待审文本：\n${selectedSource?.content || current?.content || ""}`
          : `${instruction || config.action}\n\n当前工作层级：${metadata.nodeType ? outlineNodeLabels[metadata.nodeType] || metadata.nodeType : "当前模块"}\n关联人物：${linkedNames.join("、") || "未指定"}\n\n选定承接资料：\n${selectedSource ? `【${selectedSource.title}】\n${selectedSource.content}` : "未选择"}\n\n当前草稿：\n${current?.content || ""}`;
      const result = await invoke<{
        content: string;
        provider: string;
        model: string;
        demo: boolean;
      }>("generate_task", {
        projectId: project.id,
        task: module,
        input: request,
        context: `故事种子：${project.initialIdea}\n\n${context}`,
      });
      setPreview({
        content: result.content,
        provider: result.provider,
        model: result.model,
      });
      setNotice(`${result.provider} · ${result.model}`);
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }
  async function importSamples(files: FileList | null) {
    if (!files) return;
    let lastId = "";
    for (const file of [...files]) {
      const saved = await invoke<Artifact>("save_artifact", {
        artifact: {
          ...blank(file.name),
          kind: "voice_sample",
          content: await file.text(),
          status: "source",
          metadataJson: JSON.stringify({ originalFileName: file.name }),
        },
      });
      lastId = saved.id;
    }
    await refresh(lastId);
    setNotice("原始样文已单独保存，不会被AI分析结果覆盖");
  }

  async function acceptPreview() {
    if (!preview) return;
    const source = allItems.find((item) => item.id === sourceArtifactId) || current;
    const saved = await invoke<Artifact>("save_artifact", {
      artifact: {
        id: "",
        projectId: project.id,
        kind: module === "editing" ? "review" : config.kind,
        title:
          module === "editing"
            ? `${source?.title || "正文"} · 审校报告`
            : `${current?.title || config.newTitle} · AI建议版本`,
        content: preview.content,
        status: module === "drafting" ? "revision" : "candidate",
        metadataJson: JSON.stringify({
          ...readArtifactMeta(current),
          parentVersionId: source?.id || "",
          generatedBy: `${preview.provider} · ${preview.model}`,
        }),
        updatedAt: "",
      },
    });
    setPreview(null);
    await refresh(saved.id);
    setNotice("已另存为新版本；原稿保持不变");
  }

  async function saveChapterAndCheck() {
    if (!current || current.kind !== "chapter" || !current.content.trim()) return;
    setBusy(true);
    try {
      const chapter = await invoke<Artifact>("save_artifact", { artifact: current });
      const result = await invoke<{ content: string; provider: string; model: string }>(
        "generate_task",
        {
          projectId: project.id,
          task: "continuity",
          input: `从下面这份已经写出的正文中提取时间、地点、人物状态、知识变化、物品、伤势、新增或回收伏笔，以及下一章必须承接的内容。不要发明正文没有出现的未来事件。\n\n${chapter.content}`,
          context: `章节：${chapter.title}`,
        },
      );
      await invoke<Artifact>("save_artifact", {
        artifact: {
          id: "",
          projectId: project.id,
          kind: "continuity",
          title: `${chapter.title} · 连续性记录`,
          content: result.content,
          status: "candidate",
          metadataJson: JSON.stringify({ sourceChapterId: chapter.id }),
          updatedAt: "",
        },
      });
      await refresh(chapter.id);
      setNotice("正文已保存；连续性记录已生成，等待你确认");
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }
  async function exportAll() {
    const paths = await invoke<string[]>("export_project", {
      projectId: project.id,
    });
    setNotice(
      `已导出到下载文件夹：${paths.map((path) => path.split("/").pop()).join("、")}`,
    );
  }
  return (
    <section className="artifact-workspace">
      <header>
        <div>
          <p className="eyebrow">{project.title}</p>
          <h1>{config.title}</h1>
          <span>{config.description}</span>
        </div>
        <div>
          <button onClick={exportAll}>导出全书</button>
          <button className="primary" onClick={() => setCurrent(blank())}>
            ＋ 新建
          </button>
        </div>
      </header>
      <section className="artifact-workflow-card">
        <div>
          <b>现在做什么</b>
          <p>{artifactWorkflow[module]?.now}</p>
        </div>
        <div>
          <b>做到这里就够了</b>
          <p>{artifactWorkflow[module]?.enough}</p>
        </div>
        <div>
          <b>暂时不用想</b>
          <p>{artifactWorkflow[module]?.later}</p>
        </div>
      </section>
      <div className="artifact-layout">
        <aside>
          <strong>项目内容</strong>
          {config.templates.map((template) => (
            <button
              className="template"
              onClick={() => setCurrent(blank(template))}
              key={template}
            >
              ＋ {template}
            </button>
          ))}
          <div className="artifact-list">
            {items.map((item) => {
              const meta = readArtifactMeta(item);
              return (
              <button
                className={current?.id === item.id ? "active" : ""}
                onClick={() => {
                  setCurrent(item);
                  setPreview(null);
                }}
                key={item.id}
                style={module === "outline" ? { paddingLeft: `${12 + (["book", "volume", "storyline", "chapter", "scene"].indexOf(meta.nodeType) + 1) * 8}px` } : undefined}
              >
                <span>
                  {item.kind === "voice_sample"
                    ? "原始样文"
                    : module === "outline"
                      ? outlineNodeLabels[meta.nodeType] || item.status
                      : item.status}
                </span>
                <b>{item.title}</b>
                <small>
                  {new Date(item.updatedAt).toLocaleDateString("zh-CN")}
                </small>
              </button>
              );
            })}
          </div>
        </aside>
        {current ? (
          <article className="artifact-editor">
            <div className="editor-toolbar">
              <input
                value={current.title}
                onChange={(e) =>
                  setCurrent({ ...current, title: e.target.value })
                }
              />
              <select
                value={current.status}
                onChange={(e) =>
                  setCurrent({ ...current, status: e.target.value })
                }
              >
                {current.kind === "voice_sample" ? (
                  <option value="source">原始样文</option>
                ) : config.kind === "chapter" ? (
                  <>
                    <option value="draft">初稿</option>
                    <option value="revision">修订稿</option>
                    <option value="final">作者确认稿</option>
                  </>
                ) : (
                  <>
                    <option value="candidate">候选</option>
                    <option value="provisional">暂定</option>
                    <option value="confirmed">已确认</option>
                  </>
                )}
              </select>
              <button onClick={save}>保存</button>
            </div>
            {module === "outline" && (
              <section className="artifact-structure-controls">
                <label>
                  当前层级
                  <select
                    value={readArtifactMeta(current).nodeType || "storyline"}
                    onChange={(event) => updateMetadata({ nodeType: event.target.value })}
                  >
                    {Object.entries(outlineNodeLabels).map(([value, label]) => (
                      <option value={value} key={value}>{label}</option>
                    ))}
                  </select>
                </label>
                <label>
                  上级结构
                  <select
                    value={readArtifactMeta(current).parentId || ""}
                    onChange={(event) => updateMetadata({ parentId: event.target.value })}
                  >
                    <option value="">无上级／全书根节点</option>
                    {items.filter((item) => item.id && item.id !== current.id).map((item) => (
                      <option value={item.id} key={item.id}>{item.title}</option>
                    ))}
                  </select>
                </label>
              </section>
            )}
            {["outline", "drafting"].includes(module) && profiles.length > 0 && (
              <section className="artifact-character-links">
                <b>关联人物</b>
                <span>AI只重点读取这些人物在当前节点里的目标、选择和关系变化。</span>
                <div>
                  {profiles.map((profile) => {
                    const selected = (readArtifactMeta(current).characterIds || []).includes(profile.id);
                    return (
                      <label key={profile.id}>
                        <input
                          type="checkbox"
                          checked={selected}
                          onChange={() => {
                            const ids = readArtifactMeta(current).characterIds || [];
                            updateMetadata({
                              characterIds: selected
                                ? ids.filter((id: string) => id !== profile.id)
                                : [...ids, profile.id],
                            });
                          }}
                        />
                        {profile.name}
                      </label>
                    );
                  })}
                </div>
              </section>
            )}
            {["drafting", "continuity", "editing"].includes(module) && (
              <label className="artifact-source-select">
                {module === "drafting" ? "承接哪个大纲节点" : "检查哪个正文版本"}
                <select
                  value={sourceArtifactId}
                  onChange={(event) => setSourceArtifactId(event.target.value)}
                >
                  <option value="">未选择</option>
                  {allItems
                    .filter((item) => module === "drafting" ? item.kind === "outline" : item.kind === "chapter")
                    .map((item) => <option value={item.id} key={item.id}>{item.title} · {item.status}</option>)}
                </select>
              </label>
            )}
            <textarea
              className={config.kind === "chapter" ? "manuscript" : ""}
              value={current.content}
              onChange={(e) =>
                setCurrent({ ...current, content: e.target.value })
              }
              placeholder={config.placeholder}
            />
            {module === "voice" && (
              <label className="file-import">
                导入你的 TXT / Markdown 样文
                <input
                  type="file"
                  accept=".txt,.md,text/plain,text/markdown"
                  multiple
                  onChange={(e) => importSamples(e.target.files)}
                />
              </label>
            )}
            <footer className="ai-assist">
              <div>
                <b>AI 协作指令</b>
                <input
                  value={instruction}
                  onChange={(e) => setInstruction(e.target.value)}
                  placeholder={`例如：${config.action}，但不要擅自改动已确认设定`}
                />
                <div className="artifact-assist-options">
                  {(artifactAssistOptions[module] || []).map((option) => (
                    <button type="button" onClick={() => setInstruction(option)} key={option}>
                      {option.slice(0, 18)}…
                    </button>
                  ))}
                </div>
              </div>
              {module === "editing" && (
                <select
                  value={level}
                  onChange={(e) => setLevel(e.target.value)}
                >
                  <option>L0 纠错</option>
                  <option>L1 轻度润色</option>
                  <option>L2 叙事优化</option>
                  <option>L3 深度改写</option>
                  <option>L4 编辑重构</option>
                </select>
              )}
              <button disabled={busy} onClick={generate}>
                {busy ? "正在处理……" : config.action}
              </button>
            </footer>
            {module === "drafting" && current.content.trim() && (
              <button
                className="continuity-after-save"
                disabled={busy}
                onClick={saveChapterAndCheck}
              >
                保存本章并生成连续性记录
              </button>
            )}
            {preview && (
              <section className="artifact-ai-preview">
                <header>
                  <div>
                    <span>AI结果预览 · 尚未写入原稿</span>
                    <b>{preview.provider} · {preview.model}</b>
                  </div>
                  <div>
                    <button onClick={() => setPreview(null)}>放弃</button>
                    <button className="primary" onClick={acceptPreview}>另存为新版本</button>
                  </div>
                </header>
                <pre>{preview.content}</pre>
              </section>
            )}
            {notice && <p className="workspace-notice">{notice}</p>}
          </article>
        ) : (
          <div className="artifact-welcome">
            <i>{stages.find((stage) => stage[0] === module)?.[1]}</i>
            <h2>选择已有内容，或新建一项</h2>
            <p>{config.description}</p>
          </div>
        )}
      </div>
    </section>
  );
}

function Settings({
  providers,
  onBack,
  onSaved,
}: {
  providers: Provider[];
  onBack: () => void;
  onSaved: () => Promise<void>;
}) {
  const emptyProfile = (): Provider => ({
    id: "",
    providerId: "qwen",
    name: "千问",
    label: "千问 · 新模型",
    protocol: "chat",
    baseUrl: "",
    model: "",
    configured: false,
  });
  const [selectedId, setSelectedId] = useState(providers[0]?.id || "new");
  const [draft, setDraft] = useState<Provider>(providers[0] || emptyProfile());
  const [key, setKey] = useState("");
  const [notice, setNotice] = useState("");
  const [routes, setRoutes] = useState<TaskRoute[]>([]);
  useEffect(() => {
    const selected = providers.find((profile) => profile.id === selectedId);
    if (selected) {
      setDraft(selected);
      setKey("");
      setNotice("");
    }
  }, [selectedId, providers]);
  useEffect(() => {
    invoke<TaskRoute[]>("list_task_routes").then(setRoutes);
  }, []);
  async function save(e: React.FormEvent) {
    e.preventDefault();
    const saved = await invoke<Provider>("save_provider", {
      provider: draft,
      apiKey: key,
    });
    await onSaved();
    setSelectedId(saved.id);
    setDraft(saved);
    setKey("");
    setNotice("模型实例已保存；密钥存放在 macOS 钥匙串，启动应用时不会读取");
  }
  function startNew() {
    setSelectedId("new");
    setDraft(emptyProfile());
    setKey("");
    setNotice("");
  }
  function selectVendor(providerId: string) {
    const vendor =
      vendorPresets.find((item) => item.id === providerId) || vendorPresets[3];
    setDraft((current) => ({
      ...current,
      providerId: vendor.id,
      name: vendor.name,
      protocol: vendor.protocol,
      baseUrl: current.id ? current.baseUrl : vendor.baseUrl,
      model: current.id ? current.model : vendor.model,
      label: current.id ? current.label : `${vendor.name} · 新模型`,
    }));
  }
  async function routeTask(task: string, providerId: string) {
    await invoke("save_task_route", { task, providerId });
    setRoutes((current) =>
      current.map((route) =>
        route.task === task ? { ...route, providerId } : route,
      ),
    );
  }
  return (
    <main className="settings-view">
      <button className="back" onClick={onBack}>
        ← 返回书桌
      </button>
      <section>
        <p className="eyebrow">模型与本地数据</p>
        <h1>连接你的创作模型</h1>
        <p className="lead">
          同一家厂商可以创建多个模型实例，每个实例独立保存模型名称、接口和密钥，不会互相覆盖。
        </p>
        <nav className="profile-nav">
          {providers.map((provider) => (
            <button
              className={provider.id === selectedId ? "active" : ""}
              onClick={() => setSelectedId(provider.id)}
              key={provider.id}
            >
              <i className={provider.configured ? "online" : ""} />
              {provider.label}
              <small>{provider.configured ? "已连接" : "未配置"}</small>
            </button>
          ))}
          <button
            className={
              selectedId === "new" ? "active add-profile" : "add-profile"
            }
            onClick={startNew}
            type="button"
          >
            <b>＋</b>
            新增模型
            <small>同厂商可添加多个</small>
          </button>
        </nav>
        <form onSubmit={save}>
          <div className="profile-fields">
            <label>
              模型实例名称
              <input
                required
                value={draft.label}
                onChange={(e) =>
                  setDraft((current) => ({
                    ...current,
                    label: e.target.value,
                  }))
                }
                placeholder="例如：千问 · 正文写作"
              />
            </label>
            <label>
              厂商
              <select
                value={draft.providerId}
                onChange={(e) => selectVendor(e.target.value)}
              >
                {vendorPresets.map((vendor) => (
                  <option key={vendor.id} value={vendor.id}>
                    {vendor.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <label>
            API Base URL
            <input
              required
              value={draft.baseUrl}
              onChange={(e) =>
                setDraft((current) => ({
                  ...current,
                  baseUrl: e.target.value,
                }))
              }
              placeholder="https://…/v1"
            />
          </label>
          <label>
            模型名称
            <input
              required
              value={draft.model}
              onChange={(e) =>
                setDraft((current) => ({
                  ...current,
                  model: e.target.value,
                }))
              }
              placeholder="填写服务商提供的模型 ID"
            />
          </label>
          <label>
            API Key
            <input
              type="password"
              autoComplete="off"
              value={key}
              onChange={(e) => setKey(e.target.value)}
              placeholder={
                draft.configured
                  ? "已保存；留空则保持不变"
                  : "仅保存在系统钥匙串；真正调用模型时才读取"
              }
            />
          </label>
          {notice && <p className="success">{notice}</p>}
          <button className="primary full">
            保存“{draft.label || draft.name}”
          </button>
        </form>
        <section className="route-settings">
          <h2>按创作任务分配模型</h2>
          <p>留空时自动选择任一已连接模型；每个环节可以使用不同模型。</p>
          {stages.map(([task, , label]) => (
            <label key={task}>
              <span>{label}</span>
              <select
                value={
                  routes.find((route) => route.task === task)?.providerId || ""
                }
                onChange={(e) => routeTask(task, e.target.value)}
              >
                <option value="">自动选择</option>
                {providers.map((provider) => (
                  <option key={provider.id} value={provider.id}>
                    {provider.label}
                    {provider.configured ? "" : "（未配置）"}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </section>
      </section>
    </main>
  );
}
