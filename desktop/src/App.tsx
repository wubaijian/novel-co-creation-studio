import {distinctDeferredQuestions} from './questionDisplay';
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import "./App.css";
import CreativeMaintenance from "./CreativeMaintenance";
import CoWriting from "./CoWriting";
import CharacterNaming from "./CharacterNaming";
import {useSafeEditor} from './useSafeEditor';
import {useDiscussionInput} from './useDiscussionInput';
import './Preparation.css';
import PreparationRoom from './PreparationRoom';

export type Project = {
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
export type MemoryItem = {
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
export type Artifact = {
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
export type CharacterProfile = {
  id: string;
  projectId: string;
  name: string;
  aliases?: string[];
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
export type SettingQuestion = {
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
export type SettingSession = {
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
  proseRecords?: {id:string;title:string;content:string}[];
  memoryItems: MemoryItem[];
  lastTurn?: SettingTurn;
};
type OutlineChange = {
  id: string;
  title: string;
  content: string;
  changeKind: "add" | "update" | "remove" | "defer";
  status: "pending" | "accepted" | "deferred" | "rejected";
  sourceText: string;
  reason: string;
  conflictText: string;
  updatedAt: string;
};
type OutlineTurn = {
  understanding?: string;
  draftRevision?: string;
  sectionReady?: boolean;
  readinessScore?: number;
  readyReason?: string;
  provider?: string;
  model?: string;
  reviewRequired?: boolean;
  conflicts?: Array<{ description?: string; impact?: string }>;
};
type OutlineSnapshot = {
  id: string;
  title: string;
  content: string;
  createdAt: string;
};
export type OutlineSession = {
  sessionId: string;
  artifactId: string;
  sessionNo: number;
  status: "active" | "review" | "completed";
  roundCount: number;
  roundLimit: number;
  stopReason: string;
  messages: Message[];
  questions: SettingQuestion[];
  changes: OutlineChange[];
  snapshots: OutlineSnapshot[];
  lastTurn?: OutlineTurn;
};
type OutlineStarter = {
  summary: string;
  basis: string[];
  assumptions: string[];
  decisions: string[];
  sections: Array<{ title: string; content: string }>;
  draft: string;
  stageGoal?: string;
  exitCondition?: string;
  provider?: string;
  model?: string;
};
type NewOutlineDraft = {
  nodeType: string;
  title: string;
  parentId: string;
  startMode: "blank" | "guided" | "ai";
  seed: string;
};
type WritingProgress = { finalChapterCount: number; lastReviewedChapterCount: number; chaptersSinceReview: number; nextReviewIn: number; reviewDue: boolean };
type CreationEvent = {
  id: string;
  eventType: string;
  title: string;
  summary: string;
  sourceKind: string;
  sourceId: string;
  status: string;
  metadataJson: string;
  createdAt: string;
};
type IdeaPlacement = {
  understanding: string;
  targetType: string;
  title: string;
  content: string;
  reason: string;
  relatedSourceId: string;
  provider?: string;
  model?: string;
};
type StarterPackNode = { title: string; content: string; stageGoal?: string; exitCondition?: string };
type StoryStarterPack = {
  summary: string;
  basis: string[];
  assumptions: string[];
  decisions: string[];
  book: StarterPackNode;
  volume: StarterPackNode;
  phase: StarterPackNode;
  storyline: StarterPackNode;
  chapter: StarterPackNode;
  scene: StarterPackNode;
  provider?: string;
  model?: string;
};
type StorylineBeat = {
  id: string;
  positionId: string;
  beatType: "appear" | "progress" | "turn" | "pause" | "payoff";
  planStatus: "planned" | "actual";
  summary: string;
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
  continuity: "伏笔与时间线",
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
          onRefresh={async()=>{try{setStudio(await invoke<Studio>('load_studio',{projectId:studio.project.id}));}catch(e){setError(String(e));}}}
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

const creationEventLabels: Record<string, string> = {
  project_created: "故事建立",
  setting_confirmed: "设定确认",
  setting_status_changed: "设定状态变化",
  artifact_created: "建立工作稿",
  artifact_confirmed: "内容确认",
  artifact_trashed: "移入历史",
  outline_updated: "大纲更新",
  outline_confirmed: "大纲确认",
  chapter_finalized: "章节定稿",
  starter_pack_adopted: "采用起步示范链",
  idea_placed: "灵感已归位",
  storyline_updated: "故事线轨道更新",
  creative_review: "创作检查",
  review_decision: "作者处理意见",
  branch_saved: "保留备用方案",
  branch_adopted: "采用备用方案",
};

const ideaTargetLabels: Record<string, string> = {
  character: "人物",
  relationship: "人物关系",
  world: "世界规则",
  plot: "剧情方向",
  ending: "结局方向",
  style: "文风",
  storyline: "故事线",
  phase: "剧情阶段",
  chapter: "章节大纲",
  scene: "场景想法",
  continuity: "伏笔／时间事实",
};

function readCreationMeta(event: CreationEvent) {
  try {
    return JSON.parse(event.metadataJson || "{}");
  } catch {
    return {};
  }
}

function creationEventArea(event: CreationEvent) {
  if (event.sourceKind === "outline" || event.eventType.startsWith("outline_") || event.eventType === "starter_pack_adopted") return "outline";
  if (event.sourceKind === "chapter" || event.eventType === "chapter_finalized") return "drafting";
  if (event.sourceKind === "continuity") return "continuity";
  if (["voice", "voice_sample"].includes(event.sourceKind)) return "voice";
  if (event.sourceKind === "review") return "editing";
  if (event.sourceKind === "memory") {
    const category = readCreationMeta(event).category || readCreationMeta(event).targetType;
    return ["character", "relationship"].includes(category) ? "character" : "setting";
  }
  return "interview";
}

function compactEventSummary(value: string, limit = 140) {
  const clean = value.replace(/[#>*_`\n]+/g, " ").replace(/\s+/g, " ").trim();
  return clean.length > limit ? `${clean.slice(0, limit)}…` : clean;
}

function TimelinePeek({ projectId, scope }: { projectId: string; scope: string }) {
  const [events, setEvents] = useState<CreationEvent[]>([]);
  useEffect(() => {
    invoke<CreationEvent[]>("list_creation_events", { projectId, limit: 40 })
      .then((rows) => setEvents(rows.filter((event) => scope === "interview" || creationEventArea(event) === scope).slice(0, 3)))
      .catch(() => setEvents([]));
  }, [projectId, scope]);
  return (
    <details className="timeline-peek">
      <summary>
        <span>本部分最近变化</span>
        <b>{events.length ? `${events.length} 条` : "暂无"}</b>
      </summary>
      {events.length ? events.map((event) => (
        <article key={event.id}>
          <i />
          <div>
            <span>{creationEventLabels[event.eventType] || "创作变化"} · {new Date(event.createdAt).toLocaleDateString("zh-CN")}</span>
            <b>{event.title}</b>
            {event.summary && <p>{compactEventSummary(event.summary, 100)}</p>}
          </div>
        </article>
      )) : <p>这里还没有已经确认或保存的关键变化。</p>}
    </details>
  );
}

function IdeaInbox({
  project,
  artifacts,
  onSaved,
}: {
  project: Project;
  artifacts: Artifact[];
  onSaved: () => void;
}) {
  const [idea, setIdea] = useState("");
  const [placement, setPlacement] = useState<IdeaPlacement | null>(null);
  const [parentId, setParentId] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const outlineParents: Record<string, string[]> = {
    storyline: ["book", "volume", "phase"],
    phase: ["volume"],
    chapter: ["volume", "phase"],
    scene: ["chapter"],
  };
  const possibleParents = placement
    ? artifacts.filter((item) => item.kind === "outline" && (outlineParents[placement.targetType] || []).includes(readArtifactMeta(item).nodeType) && item.status !== "trashed")
    : [];

  async function classify() {
    if (!idea.trim()) return;
    setBusy(true);
    setNotice("");
    try {
      const value = await invoke<IdeaPlacement>("classify_idea", { projectId: project.id, idea });
      const targetType = ideaTargetLabels[value.targetType] ? value.targetType : "plot";
      const safe = {
        ...value,
        targetType,
        title: value.title || idea.trim().slice(0, 18),
        content: value.content || idea.trim(),
        relatedSourceId: value.relatedSourceId || "",
      };
      setPlacement(safe);
      const allowed = outlineParents[targetType] || [];
      const suggested = artifacts.find((item) => item.id === safe.relatedSourceId && allowed.includes(readArtifactMeta(item).nodeType));
      const fallback = artifacts.find((item) => item.kind === "outline" && allowed.includes(readArtifactMeta(item).nodeType) && item.status !== "trashed");
      setParentId(suggested?.id || fallback?.id || "");
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function savePlacement() {
    if (!placement) return;
    setBusy(true);
    setNotice("");
    try {
      await invoke("save_idea_placement", {
        projectId: project.id,
        idea,
        targetType: placement.targetType,
        title: placement.title,
        content: placement.content,
        parentId,
      });
      setNotice(`已放入“${ideaTargetLabels[placement.targetType]}”，状态为“以后再想”；不会直接约束正文。`);
      setIdea("");
      setPlacement(null);
      setParentId("");
      onSaved();
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="idea-inbox">
      <header>
        <div>
          <span>随手记，不必先判断放哪里</span>
          <h2>灵感收集箱</h2>
        </div>
        <b>归类只是建议</b>
      </header>
      <div className="idea-inbox-entry">
        <textarea value={idea} onChange={(event) => setIdea(event.target.value)} placeholder="例如：我突然想到，主角第一次见到神迹时不是敬畏，而是觉得它正在撒谎。" />
        <button className="primary" disabled={busy || !idea.trim()} onClick={classify}>{busy ? "正在判断……" : "帮我判断放哪里"}</button>
      </div>
      {placement && <section className="idea-placement-review">
        <header><div><b>AI建议放入：{ideaTargetLabels[placement.targetType]}</b><span>{placement.reason}</span></div><small>{placement.provider || "AI"} · {placement.model || "自动归类"}</small></header>
        <label>作者可以改归属<select value={placement.targetType} onChange={(event) => {
          const targetType = event.target.value;
          setPlacement({ ...placement, targetType });
          const allowed = outlineParents[targetType] || [];
          setParentId(artifacts.find((item) => item.kind === "outline" && allowed.includes(readArtifactMeta(item).nodeType) && item.status !== "trashed")?.id || "");
        }}>{Object.entries(ideaTargetLabels).map(([value, label]) => <option value={value} key={value}>{label}</option>)}</select></label>
        {Object.hasOwn(outlineParents, placement.targetType) && <label>归到哪个上级下<select value={parentId} onChange={(event) => setParentId(event.target.value)}><option value="">暂不指定，先放进灵感箱</option>{possibleParents.map((item) => <option value={item.id} key={item.id}>{outlineNodeLabels[readArtifactMeta(item).nodeType]} · {item.title}</option>)}</select></label>}
        <label>条目名称<input value={placement.title} onChange={(event) => setPlacement({ ...placement, title: event.target.value })} /></label>
        <label>整理后的内容<textarea value={placement.content} onChange={(event) => setPlacement({ ...placement, content: event.target.value })} /></label>
        <p>AI理解：{placement.understanding}</p>
        <footer><button onClick={() => setPlacement(null)}>重新说</button><button className="primary" disabled={busy || !placement.title.trim() || !placement.content.trim()} onClick={savePlacement}>确认归位</button></footer>
      </section>}
      {notice && <p className="idea-inbox-notice">{notice}</p>}
    </section>
  );
}

function CreationTimeline({ project, onNavigate }: { project: Project; onNavigate: (module: (typeof stages)[number][0]) => void }) {
  const [events, setEvents] = useState<CreationEvent[]>([]);
  const [artifacts, setArtifacts] = useState<Artifact[]>([]);
  const [filter, setFilter] = useState("focus");
  const [loading, setLoading] = useState(true);
  const reload = useCallback(async () => {
    setLoading(true);
    try {
      const [eventRows, artifactRows] = await Promise.all([
        invoke<CreationEvent[]>("list_creation_events", { projectId: project.id, limit: 300 }),
        invoke<Artifact[]>("list_artifacts", { projectId: project.id, kind: null }),
      ]);
      setEvents(eventRows);
      setArtifacts(artifactRows);
    } finally {
      setLoading(false);
    }
  }, [project.id]);
  useEffect(() => { void reload(); }, [reload]);
  const keyTypes = new Set(["creative_review", "review_decision", "branch_saved", "branch_adopted", "project_created", "setting_confirmed", "setting_status_changed", "outline_updated", "outline_confirmed", "chapter_finalized", "starter_pack_adopted", "idea_placed", "storyline_updated", "artifact_confirmed", "artifact_trashed"]);
  const matchingEvents = events.filter((event) => {
    if (filter === "all") return true;
    if (filter === "focus") return keyTypes.has(event.eventType) || ["unresolved", "provisional"].includes(event.status) && event.eventType === "idea_placed";
    if (filter === "pending") return ["unresolved", "provisional"].includes(event.status);
    return creationEventArea(event) === filter;
  });
  const visible = filter === "focus" ? matchingEvents.slice(0, 18) : matchingEvents;
  const lastKey = events.find((event) => keyTypes.has(event.eventType));
  const currentPhase = events.some((event) => event.eventType === "chapter_finalized") ? "写作与维护" : events.some((event) => ["outline_confirmed", "outline_updated", "starter_pack_adopted"].includes(event.eventType)) ? "搭建故事骨架" : project.stage === "inspiration" ? "发现故事" : "搭建人物与设定";
  const latestBySource = new Map<string, CreationEvent>();
  for (const event of events) if (event.sourceId && !latestBySource.has(event.sourceId)) latestBySource.set(event.sourceId, event);
  const unresolvedCount = [...latestBySource.values()].filter((event) => ["unresolved", "provisional"].includes(event.status) && event.eventType !== "artifact_created").length;
  return (
    <section className="creation-timeline-page">
      <header>
        <div><p className="eyebrow">{project.title} · 创作演化记录</p><h1>创作时间线</h1><span>这里只串联关键决定、变化与定稿事实；完整内容收在每条记录的详情里。</span></div>
        <button onClick={() => onNavigate("interview")}>返回创作</button>
      </header>
      <section className="timeline-current-state">
        <div><span>当前创作阶段</span><b>{currentPhase}</b><p>{lastKey ? `最近变化：${lastKey.title}` : "故事刚刚建立，可以从任何已经想到的地方开始。"}</p></div>
        <div><span>还需要以后决定</span><b>{unresolvedCount} 项</b><p>暂定内容不会自动变成正式设定。</p></div>
        <nav><button onClick={() => onNavigate("setting")}>看设定</button><button onClick={() => onNavigate("outline")}>看大纲</button><button onClick={() => onNavigate("drafting")}>去写正文</button></nav>
      </section>
      <IdeaInbox project={project} artifacts={artifacts} onSaved={() => void reload()} />
      <CreativeMaintenance key={project.id} projectId={project.id} />
      <section className="timeline-board">
        <header><div><b>故事是怎样一步步变成现在的</b><span>默认只显示近期关键变化；旧方案仍可在“全部记录”里追溯。</span></div></header>
        <nav className="timeline-filters">
          {[ ["focus", "现在最重要"], ["all", "全部记录"], ["setting", "设定"], ["character", "人物"], ["outline", "大纲"], ["drafting", "正文"], ["pending", "以后再想"] ].map(([value, label]) => <button className={filter === value ? "active" : ""} onClick={() => setFilter(value)} key={value}>{label}</button>)}
        </nav>
        {loading ? <div className="timeline-empty">正在整理创作变化……</div> : visible.length ? <div className="timeline-list">{visible.map((event) => (
          <article className={`timeline-event event-${creationEventArea(event)}`} key={event.id}>
            <i />
            <div>
              <header><span>{creationEventLabels[event.eventType] || "创作变化"}</span><time>{new Date(event.createdAt).toLocaleString("zh-CN", { month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" })}</time></header>
              <h3>{event.title}</h3>
              {event.summary && <p>{compactEventSummary(event.summary)}</p>}
              <footer><b>{event.status === "confirmed" || event.status === "final" ? "当前有效" : ["trashed", "rejected", "deprecated"].includes(event.status) ? "历史记录" : "以后再想"}</b>{event.summary && <details><summary>查看完整记录</summary><pre>{event.summary}</pre></details>}</footer>
            </div>
          </article>
        ))}</div> : <div className="timeline-empty">这个筛选下还没有记录。</div>}
      </section>
    </section>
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
  onRefresh,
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
  onRefresh: () => Promise<void>;
}) {
  const [text, setText] = useState("");
  const [module, setModule] = useState<(typeof stages)[number][0]>("interview");
  const [rebuilding, setRebuilding] = useState(false);
  const [memoryNotice, setMemoryNotice] = useState("");
  const [finishing, setFinishing] = useState(false);
  const [timelineOpen, setTimelineOpen] = useState(false);
  const [cowriteOpen, setCowriteOpen] = useState(true);
  const [preparationOpen,setPreparationOpen]=useState(false);
  const [preparationStart,setPreparationStart]=useState<PreparationArea>("book");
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
  }, [studio.project.id, module, cowriteOpen]);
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
  if(preparationOpen)return <PreparationDesk project={studio.project} initialArea={preparationStart} onWrite={()=>{setPreparationOpen(false);setCowriteOpen(true);void onRefresh();}} onLegacy={()=>{setPreparationOpen(false);setCowriteOpen(false);void onRefresh();}}/>;
  if (cowriteOpen) return <CoWriting key={studio.project.id} projectId={studio.project.id} title={studio.project.title} onPreparation={()=>{setPreparationStart('book');setPreparationOpen(true);}} onExit={() => {setCowriteOpen(false);void onRefresh();}} onMaterials={(target) => {if(['setting','character','outline','timeline'].includes(target)){setPreparationStart(target==='character'?'character':target==='setting'?'world':target==='timeline'?'continuity':'book');setPreparationOpen(true);}else{setCowriteOpen(false);setModule(target as (typeof stages)[number][0]);}void onRefresh();}} />;
  return (
    <main className="studio">
      <aside className="stage-rail">
        <button className="back" onClick={onBack}>
          ← 所有故事
        </button>
        <button className="cowrite-entry" onClick={() => setCowriteOpen(true)}><b>进入共创 · 试用</b><small>说出想法，让AI帮你写出来</small></button>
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
          onStart={() => {
            if (!currentGuidance) return;
            setTimelineOpen(false);
            setModule(currentGuidance.module);
          }}
          onChange={() =>
            setGuidanceIndex((current) =>
              guidanceOptions.length ? current + 1 : current,
            )
          }
          onDefer={() => void deferCurrentGuidance()}
          onRestore={() => void restoreGuidance()}
        />
        <button className={timelineOpen ? "project-timeline-entry active" : "project-timeline-entry"} onClick={() => setTimelineOpen(true)}>
          <i>迹</i>
          <span><b>创作时间线</b><small>看清关键变化与待决定内容</small></span>
        </button>
        {stages.map(([id, glyph, label], index) => {
          const previousPhase = index ? stagePhases[stages[index - 1][0]] : "";
          const recommendedIndex = stages.findIndex(
            (stage) => stage[0] === adaptiveRoute.recommended,
          );
          const status =
            !timelineOpen && module === id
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
                className={`${!timelineOpen && module === id ? "stage active" : "stage"} ${adaptiveRoute.recommended === id ? "recommended" : ""}`}
                onClick={() => { setTimelineOpen(false); setModule(id); }}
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
      {timelineOpen ? (
        <CreationTimeline project={studio.project} onNavigate={(target) => { setModule(target); setTimelineOpen(false); }} />
      ) : module === "interview" ? (
        <>
          <section className="dialogue">
            <header>
              <span>01</span>
              <div>
                <p>故事种子 · 创作访谈</p>
                <h1>{studio.project.title}</h1>
              </div>
            </header>
            <TimelinePeek projectId={studio.project.id} scope="interview" />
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
      ) : module === "outline" ? (
        <OutlineWorkspace project={studio.project} />
      ) : (
        <ArtifactWorkspace project={studio.project} module={module} />
      )}
    </main>
  );
}

export type PreparationArea='book'|'premise'|'ending'|'world'|'character'|'arrangements'|'continuity';
const preparationAreas:[PreparationArea,string][]=[['book','全书走向'],['premise','故事核心'],['ending','结局方向'],['world','世界与规则'],['character','人物与关系'],['arrangements','各卷、各章的安排'],['continuity','伏笔与时间线']];
export function PreparationDesk({project,initialArea='book',onWrite,onLegacy}:{project:Project;initialArea?:PreparationArea;onWrite:()=>void;onLegacy:()=>void}){
  return <PreparationRoom project={project} initialArea={initialArea} onWrite={onWrite} onLegacy={onLegacy}/>;
}

export function DetailedPreparationDesk({project,initialArea='book',onWrite,onLegacy}:{project:Project;initialArea?:PreparationArea;onWrite:()=>void;onLegacy:()=>void}){
  const [area,setArea]=useState<PreparationArea>(initialArea);
  const [visited,setVisited]=useState<PreparationArea[]>([initialArea]);
  const [working,setWorking]=useState(false);
  const [legacyContinuity,setLegacyContinuity]=useState<Artifact[]>([]);
  const [historyOpen,setHistoryOpen]=useState(false);
  useEffect(()=>{invoke<Artifact[]>('list_artifacts',{projectId:project.id,kind:'continuity'}).then(setLegacyContinuity).catch(()=>{});},[project.id]);
  function choose(next:PreparationArea){if(working)return;setArea(next);setVisited(v=>v.includes(next)?v:[...v,next]);window.scrollTo({top:0});}
  const noAction=()=>{};
  return <main className="story-preparation"><header className="preparation-top"><div><h1>{project.title}</h1><p>选哪一项，就接着聊哪一项。不必全部完成，随时可以写正文。</p></div><nav className="desk-switch" aria-label="创作空间"><button disabled={working} onClick={onWrite}>写正文</button><button aria-current="page">故事准备</button></nav></header><div className="preparation-layout"><aside className="preparation-nav" aria-label="故事准备分类">{preparationAreas.map(([id,label])=><button key={id} disabled={working} aria-current={id===area?'page':undefined} onClick={()=>choose(id)}>{label}</button>)}<small>讨论和候选不等于正式设定。查看整理结果后，由你确认保存。</small><button disabled={working} onClick={onLegacy}>旧访谈与完整工作区</button></aside><div className="preparation-content" inert={working}>{visited.map(id=><div className="preparation-panel" key={id} hidden={area!==id}>
    {id==='book'||id==='arrangements'?<OutlineWorkspace project={project} preparation={id} active={area===id} onBusy={setWorking}/>:<>
    {id==='continuity'&&<details className="preparation-existing" open={historyOpen} onToggle={e=>setHistoryOpen(e.currentTarget.open)}><summary>原有伏笔与时间线资料 · {legacyContinuity.length} 份（保留原状态）</summary>{legacyContinuity.map(a=><details key={a.id}><summary>{a.title} · {a.status==='confirmed'?'已确认':'历史资料，需核对'}</summary><pre>{a.content}</pre></details>)}{!legacyContinuity.length&&<p>还没有旧资料，可以从一个想记住的线索开始。</p>}</details>}
    <SettingDialogueWorkspace project={project} module={id==='character'?'character':'setting'} preparation={id} active={area===id} onBusy={setWorking} guidance={null} lastCompleted="" laterItems={[]} deferredCount={0} onNavigate={noAction} onChangeGuidance={noAction} onDeferGuidance={noAction} onRestoreGuidance={noAction}/></>}
  </div>)}</div></div></main>;
}

const settingSections = [
  {id:"continuity",glyph:"线",label:"伏笔与时间线",description:"线索、先后关系与已经发生的事实；不强迫提前安排回收章节",prompt:"你想先记住哪个线索，或理清哪两件事的先后关系？没有想好回收方式也没关系。",questions:[]},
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
  const knownNames = new Set(profiles.flatMap((profile) => [profile.name,...(profile.aliases||[])]));
  const dossiers: Array<[string, MemoryItem[], CharacterProfile | undefined]> = [
    ...profiles.map(
      (profile) =>
        [profile.name, [...new Set([profile.name,...(profile.aliases||[])])].flatMap(name=>factGroups.get(name)||[]), profile] as [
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
  preparation,
  onBusy,
  active=true,
}: {
  active?:boolean;
  preparation?:PreparationArea;
  onBusy?:(busy:boolean)=>void;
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
    preparation ? "dialogue" : "overview",
  );
  const [overviewItems, setOverviewItems] = useState<MemoryItem[]>([]);
  const [profiles, setProfiles] = useState<CharacterProfile[]>([]);
  const [newCharacterName, setNewCharacterName] = useState("");
  const [namingOpen,setNamingOpen]=useState(false);
  const [newCharacterRole, setNewCharacterRole] =
    useState<CharacterProfile["role"]>("character");
  const [section, setSection] = useState<string>(
    module === "character" ? "" : preparation==='world'?'world':preparation==='continuity'?'continuity':preparation==='ending'?'ending':"premise",
  );
  const [session, setSession] = useState<SettingSession | null>(null);
  const [text, setText] = useDiscussionInput<string>(`${project.id}-setting-${section}-text`, "");
  const [answers, setAnswers] = useDiscussionInput<Record<string,string>>(`${project.id}-setting-${section}-answers`, {});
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
  useEffect(()=>{if(active)onBusy?.(busy||!!workingQuestion);},[busy,workingQuestion,onBusy,active]);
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
    if (!section||!active) return;
    refresh(section).catch((reason) => setNotice(String(reason)));
  }, [refresh, section,active]);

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
    if(busy||workingQuestion)return;
    if (selected === section) {
      setLoadingSession(true);
      void refresh(selected).catch((reason) => setNotice(String(reason)));
      return;
    }
    sessionRequest.current += 1;
    setSession(null);
    setLoadingSession(true);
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
  const closedQuestions = distinctDeferredQuestions(questions.filter((question) =>
    ["resolved", "deferred", "later"].includes(question.status),
  ));
  const percent = session
    ? Math.min(100, (session.roundCount / session.roundLimit) * 100)
    : 0;
  const hasResponse =
    Boolean(text.trim()) ||
    Object.values(answers).some((value) => value.trim());
  return (
    <section className="setting-dialogue-workspace">
      {namingOpen&&<CharacterNaming projectId={project.id} initialCharacterId={selectedProfileId} onClose={()=>setNamingOpen(false)} onSaved={async()=>{await refreshProfiles();await refreshOverview();await refresh();}}/>}
      <header>
        <div>
          <p className="eyebrow">
            {project.title} · {module === "character" ? "人物共创与确认" : "当前设定唯一入口"}
          </p>
          <h1>{preparation?preparationAreas.find(a=>a[0]===preparation)?.[1]:module === "character" ? "人物与关系" : "故事设定"}</h1>
          <span>
            {module === "character"
              ? "从一个人物、爽点或关系开始；AI负责引导和整理，只有你确认的内容才进入正式档案。"
              : "默认只看当前有效版本；旧方案仍可追溯，但不会参与正文生成。"}
          </span>
        </div>
        <div className="setting-workspace-switch" style={preparation?{display:'none'}:undefined}>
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
      {!preparation&&<TimelinePeek projectId={project.id} scope={module} />}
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
          {module === "character"&&<button disabled={busy||loadingSession} onClick={()=>setNamingOpen(true)}>人物取名 / 确认称呼</button>}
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
            settingSections.filter(item=>!preparation||preparation==='world'?["world","rules"].includes(item.id)||!preparation:item.id===preparation).map((item) => (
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
                            <span>{question.question.startsWith("这个问题以前回答过") ? "发现相似的历史回答" : "等待你的确认"}</span>
                            <h3>{question.question}</h3>
                            <blockquote>
                              <b>{question.question.startsWith("这个问题以前回答过") ? "过去回答" : "你的原回答"}</b>
                              <p>{question.authorAnswer}</p>
                            </blockquote>
                            <blockquote className="ai-understanding">
                              <b>{question.question.startsWith("这个问题以前回答过") ? "处理方式" : "AI 的理解"}</b>
                              <p>
                                {question.question.startsWith("这个问题以前回答过") ? question.reason : question.aiUnderstanding ||
                                  "正在等待AI整理本次回答"}
                              </p>
                            </blockquote>
                            <footer>
                              <button
                                onClick={() =>
                                  questionAction(question, "confirm")
                                }
                              >
                                {question.question.startsWith("这个问题以前回答过") ? "继续沿用" : "理解正确"}
                              </button>
                              <button
                                onClick={() =>
                                  questionAction(question, "clarify")
                                }
                              >
                                {question.question.startsWith("这个问题以前回答过") ? "修改旧答案" : "理解有偏差，继续修改"}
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
          {!!session?.proseRecords?.length&&<section className="setting-memory-list"><h3>从已采用正文补充的资料</h3><small>随使用版本沿用，不覆盖正式设定。来源可在共创页面“本章新增资料”核对。</small>{session.proseRecords.map(record=><article key={record.id}><h4>{record.title}</h4><p style={{whiteSpace:"pre-wrap"}}>{record.content}</p></article>)}</section>}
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
    description: "按章节和场景写作，保留初稿、修订稿和本章定稿。",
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
  phase: "剧情阶段",
  storyline: "故事线",
  chapter: "章节",
  scene: "场景",
};

const outlineDefaultTitles: Record<string, string> = {
  book: "全书骨架",
  volume: "第一卷大纲",
  phase: "新剧情阶段",
  storyline: "故事线",
  chapter: "章节大纲",
  scene: "场景节拍",
};

const outlineParentTypes: Record<string, string[]> = {
  book: [],
  volume: ["book"],
  phase: ["volume"],
  storyline: ["book", "volume", "phase"],
  chapter: ["volume", "phase"],
  scene: ["chapter"],
};

function legalOutlineParents(nodeType: string, items: Artifact[], currentId = "") {
  const allowed = outlineParentTypes[nodeType] || [];
  return items.filter((item) => item.id !== currentId && allowed.includes(readArtifactMeta(item).nodeType));
}

function outlineNodeFromTitle(title: string) {
  if (title.includes("全书")) return "book";
  if (title.includes("卷")) return "volume";
  if (title.includes("阶段")) return "phase";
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

function OutlineWorkspace({ project,preparation,onBusy,active=true }: { project: Project;preparation?:"book"|"arrangements";onBusy?:(busy:boolean)=>void;active?:boolean }) {
  const safeOutline=useSafeEditor(project.id,'outline');
  const initialized=useRef(false);
  const inScope=useCallback((item:Artifact)=>!preparation||(preparation==='book'?readArtifactMeta(item).nodeType==='book':readArtifactMeta(item).nodeType!=='book'),[preparation]);
  const [items, setItems] = useState<Artifact[]>([]);
  const [storylines, setStorylines] = useState<Artifact[]>([]);
  const [projectArtifacts, setProjectArtifacts] = useState<Artifact[]>([]);
  const [outlineItems, setOutlineItems] = useState<Artifact[]>([]);
  const [trashedItems, setTrashedItems] = useState<Artifact[]>([]);
  const [profiles, setProfiles] = useState<CharacterProfile[]>([]);
  const {current,setCurrent}=safeOutline;
  const [session, setSession] = useState<OutlineSession | null>(null);
  const [tab, setTab] = useState<"dialogue" | "draft">("dialogue");
  const [answers, setAnswers] = useDiscussionInput<Record<string,string>>(`${project.id}-outline-${current?.id||"none"}-answers`, {});
  const [text, setText] = useDiscussionInput<string>(`${project.id}-outline-${current?.id||"none"}-text`, "");
  const [candidateFeedback, setCandidateFeedback] = useState<Record<string, string>>({});
  const [candidateEdits, setCandidateEdits] = useState<Record<string, string>>({});
  const [changeEdits, setChangeEdits] = useState<Record<string, { title: string; content: string }>>({});
  const [selectedChanges, setSelectedChanges] = useState<Record<string, boolean>>({});
  const [workingQuestion, setWorkingQuestion] = useState("");
  const [trashConfirm, setTrashConfirm] = useState(false);
  const [newNode, setNewNode] = useState<NewOutlineDraft | null>(null);
  const [starter, setStarter] = useState<OutlineStarter | null>(null);
  const [starterSeed, setStarterSeed] = useState("");
  const [starterVariation, setStarterVariation] = useState("");
  const [starterSelected, setStarterSelected] = useState<Record<number, boolean>>({});
  const [starterPackOpen, setStarterPackOpen] = useState(false);
  const [starterPack, setStarterPack] = useState<StoryStarterPack | null>(null);
  const [starterPackSeed, setStarterPackSeed] = useState("");
  const [starterPackVariation, setStarterPackVariation] = useState("");
  const [repairOpen, setRepairOpen] = useState(false);
  const [storylineBoardOpen, setStorylineBoardOpen] = useState(false);
  const [beatDraft, setBeatDraft] = useState<StorylineBeat>({ id: "", positionId: "", beatType: "progress", planStatus: "planned", summary: "" });
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(false);
  const [notice, setNotice] = useState("");
  const sessionRequest = useRef(0);
  useEffect(()=>{if(active)onBusy?.(busy||!!workingQuestion);},[busy,workingQuestion,onBusy,active]);

  const refreshItems = useCallback(async (selectId?: string) => {
    const every = await invoke<Artifact[]>("list_artifacts", {
      projectId: project.id,
      kind: null,
    });
    setProjectArtifacts(every);
    const outlines = every.filter((item) => item.kind === "outline");
    const active = outlines.filter((item) => item.status !== "trashed");
    const rows = orderOutlineItems(active.filter((item) => readArtifactMeta(item).nodeType !== "storyline"));
    setOutlineItems(outlines);
    setTrashedItems(outlines.filter((item) => item.status === "trashed"));
    setStorylines(active.filter((item) => readArtifactMeta(item).nodeType === "storyline"));
    setItems(rows);
    if (selectId) setCurrent(active.find((item) => item.id === selectId) || null);
    return rows;
  }, [project.id]);

  const refreshSession = useCallback(async (artifactId: string) => {
    const request = ++sessionRequest.current;
    setLoading(true);
    try {
      const data = await invoke<OutlineSession>("load_outline_session", {
        projectId: project.id,
        artifactId,
      });
      if (request === sessionRequest.current) setSession(data);
      return data;
    } finally {
      if (request === sessionRequest.current) setLoading(false);
    }
  }, [project.id]);

  useEffect(() => {
    if(!active)return;
    refreshItems().then(rows=>{if(preparation&&!initialized.current){initialized.current=true;setCurrent(rows.find(inScope)||null);}}).catch((reason) => setNotice(String(reason)));
    invoke<CharacterProfile[]>("list_character_profiles", { projectId: project.id })
      .then(setProfiles)
      .catch(() => setProfiles([]));
  }, [project.id, refreshItems,active,preparation,inScope,setCurrent]);

  useEffect(() => {
    if (!current?.id) {
      setSession(null);
      return;
    }
    setSelectedChanges({});
    setChangeEdits({});
    setTrashConfirm(false);
    setStarter(null);
    setStarterSeed("");
    setStarterVariation("");
    setStarterSelected({});
    refreshSession(current.id).catch((reason) => setNotice(String(reason)));
  }, [current?.id, refreshSession]);


  function defaultParent(nodeType: string) {
    if (current && legalOutlineParents(nodeType, [...items, ...storylines]).some((item) => item.id === current.id)) return current.id;
    return legalOutlineParents(nodeType, items)[0]?.id || "";
  }

  function openNewNode(nodeType = preparation==='arrangements'?"volume":"book") {
    setNewNode({ nodeType, title: outlineDefaultTitles[nodeType], parentId: defaultParent(nodeType), startMode: "guided", seed: "" });
  }

  function blank(draft: NewOutlineDraft): Artifact {
    return {
      id: "",
      projectId: project.id,
      kind: "outline",
      title: draft.title.trim() || outlineDefaultTitles[draft.nodeType],
      content: "",
      status: "provisional",
      metadataJson: JSON.stringify({ nodeType: draft.nodeType, parentId: draft.parentId, characterIds: [], storylineIds: [] }),
      updatedAt: "",
    };
  }

  async function createNode() {
    if (!newNode) return;
    const proposed = blank(newNode);
    const proposedMeta = readArtifactMeta(proposed);
    const duplicate = [...items, ...storylines].find((item) => {
      const meta = readArtifactMeta(item);
      return item.title === proposed.title && !item.content.trim() && meta.nodeType === proposedMeta.nodeType && (meta.parentId || "") === (proposedMeta.parentId || "");
    });
    if (duplicate) {
      setCurrent(duplicate);
      setTab("dialogue");
      setNewNode(null);
      setNotice(`已经有一个尚未填写的“${proposed.title}”，已为你打开，不再重复创建`);
      return;
    }
    setBusy(true);
    try {
      const saved = await invoke<Artifact>("save_artifact", { artifact: proposed });
      await refreshItems(saved.id);
      const mode = newNode.startMode;
      const seed = newNode.seed;
      setNewNode(null);
      setTab(mode === "blank" ? "draft" : "dialogue");
      setNotice(`已建立“${saved.title}”；只处理${outlineNodeLabels[newNode.nodeType]}这一层，不会越级填满后面的细节`);
      if (mode === "ai") await generateStarter(saved, seed);
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function generateStarter(target = current, seed = starterSeed, variation = starterVariation) {
    if (!target?.id) return;
    setBusy(true);
    setNotice("AI正在读取已确认设定、人物档案和相关上级结构……");
    try {
      const value = await invoke<OutlineStarter>("generate_outline_starter", {
        projectId: project.id,
        artifactId: target.id,
        seed,
        variation,
      });
      const safeValue: OutlineStarter = { ...value, basis: Array.isArray(value.basis) ? value.basis : [], assumptions: Array.isArray(value.assumptions) ? value.assumptions : [], decisions: Array.isArray(value.decisions) ? value.decisions : [], sections: Array.isArray(value.sections) ? value.sections : [], draft: typeof value.draft === "string" ? value.draft : "", summary: typeof value.summary === "string" ? value.summary : "AI已生成草案，请审阅后采用。" };
      setStarter(safeValue);
      setStarterSelected(Object.fromEntries(safeValue.sections.map((_, index) => [index, true])));
      setStarterVariation("");
      setTab("dialogue");
      setNotice(`${value.provider || "AI"} · 已生成一份仅限当前层级的起始草案；查看后再决定是否采用`);
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function generateStarterPack() {
    setBusy(true);
    setNotice("AI正在把全书方向、第一阶段、故事线、第一章和开场串成一条示范链……");
    try {
      const value = await invoke<StoryStarterPack>("generate_story_starter_pack", {
        projectId: project.id,
        seed: starterPackSeed,
        variation: starterPackVariation,
      });
      const fallbackNode = (key: keyof Pick<StoryStarterPack, "book" | "volume" | "phase" | "storyline" | "chapter" | "scene">, title: string) => {
        const node = value[key];
        return typeof node === "object" && node ? { title: node.title || title, content: node.content || "等待作者补充。", stageGoal: node.stageGoal || "", exitCondition: node.exitCondition || "" } : { title, content: "等待作者补充。", stageGoal: "", exitCondition: "" };
      };
      setStarterPack({
        ...value,
        summary: value.summary || "AI已经生成一条可以整体批评和修改的起步示范链。",
        basis: Array.isArray(value.basis) ? value.basis : [],
        assumptions: Array.isArray(value.assumptions) ? value.assumptions : [],
        decisions: Array.isArray(value.decisions) ? value.decisions : [],
        book: fallbackNode("book", "全书骨架 · AI示范"),
        volume: fallbackNode("volume", "第一卷 · AI示范"),
        phase: fallbackNode("phase", "第一阶段 · AI示范"),
        storyline: fallbackNode("storyline", "核心故事线 · AI示范"),
        chapter: fallbackNode("chapter", "第1章 · AI示范"),
        scene: fallbackNode("scene", "开场场景 · AI示范"),
      });
      setStarterPackVariation("");
      setNotice(`${value.provider || "AI"} · ${value.model || "当前大纲模型"} · 示范链已生成，尚未写入大纲`);
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  function updateStarterPackNode(key: "book" | "volume" | "phase" | "storyline" | "chapter" | "scene", patch: Partial<StoryStarterPack[typeof key]>) {
    setStarterPack((value) => value ? { ...value, [key]: { ...value[key], ...patch } } : value);
  }

  async function adoptStarterPack() {
    if (!starterPack) return;
    setBusy(true);
    try {
      const saved = await invoke<Artifact[]>("adopt_story_starter_pack", { projectId: project.id, pack: starterPack });
      const latestBook = saved.find((item) => readArtifactMeta(item).starterPack && readArtifactMeta(item).nodeType === "book");
      await refreshItems(latestBook?.id);
      setStarterPack(null);
      setStarterPackOpen(false);
      setStarterPackSeed("");
      setStarterPackVariation("");
      setTab("dialogue");
      setNotice("整条示范链已放入工作区，全部仍是“工作中”；不会覆盖已有大纲，也不会直接约束正文。");
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  function adoptStarter(all: boolean) {
    if (!current || !starter) return;
    const content = all
      ? starter.draft
      : starter.sections.filter((_, index) => starterSelected[index]).map((section) => `## ${section.title}\n\n${section.content}`).join("\n\n");
    if (!content.trim()) {
      setNotice("请先勾选至少一段再采纳");
      return;
    }
    const meta = readArtifactMeta(current);
    setCurrent(value=>value?{ ...value, content: value.content.trim() ? `${value.content.trim()}\n\n${content}` : content, metadataJson: JSON.stringify({ ...meta, ...(meta.nodeType === "phase" ? { stageGoal: starter.stageGoal || meta.stageGoal || "", exitCondition: starter.exitCondition || meta.exitCondition || "" } : {}) }) }:value);
    setStarter(null);
    setTab("draft");
    setNotice(all ? "完整起始草案已进入工作稿，仍是暂定内容，可以继续修改" : "选中的部分已进入工作稿，其他部分没有保存");
  }

  function updateMetadata(patch: Record<string, unknown>) {
    setCurrent((value) => value ? { ...value, metadataJson: JSON.stringify({ ...readArtifactMeta(value), ...patch }) } : value);
  }

  async function runTurn(extra = "") {
    if (!current?.id || !session || session.status !== "active") return;
    const submittedAnswers = session.questions
      .filter((question) => question.status === "open" && answers[question.id]?.trim())
      .map((question) => ({ questionId: question.id, answer: answers[question.id].trim() }));
    const content = extra || text.trim();
    if (!submittedAnswers.length && !content) return;
    setBusy(true);
    setNotice("");
    try {
      const data = await invoke<OutlineSession>("generate_outline_turn", {
        projectId: project.id,
        artifactId: current.id,
        answers: submittedAnswers,
        content,
      });
      setSession(data);
      setAnswers({});
      setText("");
      setSelectedChanges(Object.fromEntries(data.changes.filter((change) => change.status === "pending").map((change) => [change.id, true])));
      setNotice(data.status === "review" ? data.stopReason : `${data.lastTurn?.provider || "AI"} · 已记录本轮变化`);
    } catch (reason) {
      setNotice(String(reason));
      await refreshSession(current.id);
    } finally {
      setBusy(false);
    }
  }

  async function questionAction(question: SettingQuestion, action: string) {
    if (!current) return;
    setSession(await invoke<OutlineSession>("update_outline_question_status", {
      projectId: project.id,
      artifactId: current.id,
      questionId: question.id,
      action,
    }));
    if (action === "clarify") setAnswers((value) => ({ ...value, [question.id]: question.authorAnswer }));
  }

  async function rephraseQuestion(question: SettingQuestion) {
    if (!current) return;
    setWorkingQuestion(question.id);
    try {
      setSession(await invoke<OutlineSession>("rephrase_outline_question", {
        projectId: project.id,
        artifactId: current.id,
        questionId: question.id,
      }));
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setWorkingQuestion("");
    }
  }

  async function generateDirections(question: SettingQuestion) {
    if (!current) return;
    setWorkingQuestion(question.id);
    try {
      const data = await invoke<OutlineSession>("generate_outline_candidates", {
        projectId: project.id,
        artifactId: current.id,
        questionId: question.id,
        feedback: candidateFeedback[question.id] || "",
      });
      setSession(data);
      const active = data.questions.find((item) => item.id === question.id)?.candidates.filter((candidate) => candidate.status === "active").length || 0;
      setNotice(active ? `已根据当前大纲、设定和人物档案生成 ${active} 个方向` : "没有找到不违背现有设定的可靠方向；请补充一点你的直觉，再让AI继续推导");
      setCandidateFeedback((value) => ({ ...value, [question.id]: "" }));
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setWorkingQuestion("");
    }
  }

  async function adoptDirection(candidate: SettingCandidateData) {
    if (!current) return;
    setSession(await invoke<OutlineSession>("adopt_outline_candidate", {
      projectId: project.id,
      artifactId: current.id,
      candidateId: candidate.id,
      modification: candidateEdits[candidate.id] || "",
    }));
    setNotice("这个方向已进入本轮变化，仍需你集中确认");
  }

  async function saveChange(change: OutlineChange, status = change.status) {
    if (!current) return;
    const edit = changeEdits[change.id] || { title: change.title, content: change.content };
    setSession(await invoke<OutlineSession>("update_outline_change", {
      projectId: project.id,
      artifactId: current.id,
      changeId: change.id,
      title: edit.title,
      content: edit.content,
      status,
    }));
    setChangeEdits((value) => {
      const next = { ...value };
      delete next[change.id];
      return next;
    });
  }

  async function applyChanges(useRevision: boolean) {
    if (!current) return;
    setBusy(true);
    try {
      await safeOutline.save();
      const changeIds = Object.entries(selectedChanges).filter(([, selected]) => selected).map(([id]) => id);
      const saved = await invoke<Artifact>("apply_outline_changes", {
        projectId: project.id,
        artifactId: current.id,
        changeIds,
        useRevision,
      });
      setCurrent(saved);
      await Promise.all([refreshItems(), refreshSession(saved.id)]);
      setSelectedChanges({});
      setTab("draft");
      setNotice(useRevision ? "AI建议稿已进入当前工作草稿，可以继续手动修改" : "选中的变化已加入当前工作草稿");
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function beginReview() {
    if (!current) return;
    setSession(await invoke<OutlineSession>("finish_outline_session", { projectId: project.id, artifactId: current.id }));
    setNotice("已进入集中审阅；未处理内容还没有写进正式大纲");
  }

  async function resumeDiscussion() {
    if (!current) return;
    setSession(await invoke<OutlineSession>("resume_outline_session", { projectId: project.id, artifactId: current.id }));
    setNotice("已返回讨论，当前草稿和本轮记录都保留");
  }

  async function confirmNode() {
    if (!current) return;
    try {
      await safeOutline.save();
      setSession(await invoke<OutlineSession>("confirm_outline_session", { projectId: project.id, artifactId: current.id }));
      await refreshItems(current.id);
      setNotice("当前大纲节点已由作者确认；以后仍可开启补充讨论");
    } catch (reason) {
      setNotice(String(reason));
    }
  }

  async function startSupplement() {
    if (!current) return;
    setSession(await invoke<OutlineSession>("start_outline_supplement", { projectId: project.id, artifactId: current.id }));
    setTab("dialogue");
    setNotice("已开启新的补充讨论，只处理本次新增或修改");
  }

  async function saveSnapshot() {
    if (!current) return;
    try{await safeOutline.save();}catch(e){setNotice(String(e));return;}
    setSession(await invoke<OutlineSession>("save_outline_snapshot", { projectId: project.id, artifactId: current.id }));
    setNotice("当前工作草稿已保存为历史快照");
  }

  function branchFrom(rootId: string, source = outlineItems) {
    const ids = new Set([rootId]);
    let changed = true;
    while (changed) {
      changed = false;
      for (const item of source) {
        if (!ids.has(item.id) && ids.has(readArtifactMeta(item).parentId || "")) {
          ids.add(item.id);
          changed = true;
        }
      }
    }
    return source.filter((item) => ids.has(item.id));
  }

  async function trashCurrent() {
    if (!current) return;
    setBusy(true);
    try {
      await safeOutline.save();
      const fresh=await invoke<Artifact[]>('list_artifacts',{projectId:project.id,kind:'outline'});
      const branch=branchFrom(current.id,fresh).filter(item=>item.status!=='trashed');
      for (const item of branch) {
        await invoke<Artifact>("save_artifact", {
          artifact: {
            ...item,
            status: "trashed",
            metadataJson: JSON.stringify({ ...readArtifactMeta(item), trashedFromStatus: item.status }),
          },
        });
      }
      setCurrent(null);
      setSession(null);
      setTrashConfirm(false);
      await refreshItems();
      setNotice(branch.length > 1 ? `已将 ${branch.length} 个大纲节点移到回收站` : "已移到回收站；需要时可以恢复");
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function restoreBranch(root: Artifact) {
    const branch = branchFrom(root.id).filter((item) => item.status === "trashed");
    setBusy(true);
    try {
      for (const item of branch) {
        const meta = readArtifactMeta(item);
        const { trashedFromStatus, ...rest } = meta;
        await invoke<Artifact>("save_artifact", {
          artifact: {
            ...item,
            status: typeof trashedFromStatus === "string" ? trashedFromStatus : "provisional",
            metadataJson: JSON.stringify(rest),
          },
        });
      }
      await refreshItems(root.id);
      setNotice(branch.length > 1 ? `已恢复“${root.title}”及其 ${branch.length - 1} 个子节点` : `已恢复“${root.title}”`);
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  const repairSuggestions = useMemo(() => {
    const active = [...items, ...storylines];
    const books = active.filter((item) => readArtifactMeta(item).nodeType === "book");
    const volumes = active.filter((item) => readArtifactMeta(item).nodeType === "volume");
    const phases = active.filter((item) => readArtifactMeta(item).nodeType === "phase");
    const chapters = active.filter((item) => readArtifactMeta(item).nodeType === "chapter");
    const rootBook = books.find((item) => !(readArtifactMeta(item).parentId || "")) || books[0];
    const parentFor = (item: Artifact) => {
      const meta = readArtifactMeta(item);
      const parent = active.find((candidate) => candidate.id === meta.parentId);
      if (meta.nodeType === "book") return "";
      if (parent && (outlineParentTypes[meta.nodeType] || []).includes(readArtifactMeta(parent).nodeType)) return parent.id;
      if (meta.nodeType === "volume" || meta.nodeType === "storyline") return rootBook?.id || "";
      if (meta.nodeType === "phase") return volumes[0]?.id || "";
      if (meta.nodeType === "chapter") return phases[0]?.id || volumes[0]?.id || "";
      if (meta.nodeType === "scene") return chapters[0]?.id || "";
      return "";
    };
    const actions: Array<{ item: Artifact; kind: "move" | "trash"; parentId: string; reason: string }> = [];
    for (const item of active) {
      const parentId = parentFor(item);
      const oldParent = readArtifactMeta(item).parentId || "";
      if (parentId !== oldParent) actions.push({ item, kind: "move", parentId, reason: parentId ? `移到正确的${readArtifactMeta(item).nodeType === "storyline" ? "归属范围" : "上级结构"}` : "改为全书根节点" });
    }
    const kept = new Map<string, Artifact>();
    for (const item of active) {
      if (item.content.trim()) continue;
      const meta = readArtifactMeta(item);
      const parentId = parentFor(item);
      const key = `${meta.nodeType}|${item.title.trim()}|${parentId}`;
      if (kept.has(key)) actions.push({ item, kind: "trash", parentId, reason: `与“${kept.get(key)?.title}”同层、同名且都是空白节点` });
      else kept.set(key, item);
    }
    return actions.filter((action, index) => !actions.some((other, otherIndex) => otherIndex > index && other.item.id === action.item.id && other.kind === "trash"));
  }, [items, storylines]);

  async function applyRepairs() {
    setBusy(true);
    try {
      for (const action of repairSuggestions) {
        const meta = readArtifactMeta(action.item);
        await invoke<Artifact>("save_artifact", {
          artifact: action.kind === "trash"
            ? { ...action.item, status: "trashed", metadataJson: JSON.stringify({ ...meta, parentId: action.parentId, trashedFromStatus: action.item.status }) }
            : { ...action.item, metadataJson: JSON.stringify({ ...meta, parentId: action.parentId }) },
        });
      }
      setRepairOpen(false);
      await refreshItems(current?.id);
      setNotice(`已按确认结果整理 ${repairSuggestions.length} 项；被判定为重复的空白节点已进入回收站，可以恢复`);
    } catch (reason) {
      setNotice(String(reason));
    } finally {
      setBusy(false);
    }
  }

  const displayedStorylines = storylines.map((line) => current?.id === line.id ? current : line);
  const storylinePositions = items.filter((item) => ["volume", "phase", "chapter", "scene"].includes(readArtifactMeta(item).nodeType));
  const beatTypeLabels: Record<string, string> = { appear: "出现", progress: "推进", turn: "转折", pause: "暂停", payoff: "回收" };
  const positionOrder = new Map(storylinePositions.map((item, index) => [item.id, index]));

  function explicitLineBeats(line: Artifact): StorylineBeat[] {
    const raw = readArtifactMeta(line).lineBeats;
    if (!Array.isArray(raw)) return [];
    return raw.filter((beat) => beat && typeof beat === "object").map((beat) => ({
      id: String(beat.id || crypto.randomUUID()),
      positionId: String(beat.positionId || ""),
      beatType: ["appear", "progress", "turn", "pause", "payoff"].includes(beat.beatType) ? beat.beatType : "progress",
      planStatus: beat.planStatus === "actual" ? "actual" : "planned",
      summary: String(beat.summary || ""),
    }));
  }

  function linkedStorylinesForOutline(sourceId: string) {
    const ids = new Set<string>();
    const visited = new Set<string>();
    let nextId = sourceId;
    while (nextId && !visited.has(nextId) && visited.size < 9) {
      visited.add(nextId);
      const node = items.find((item) => item.id === nextId);
      if (!node) break;
      const meta = readArtifactMeta(node);
      for (const id of Array.isArray(meta.storylineIds) ? meta.storylineIds : []) ids.add(String(id));
      nextId = meta.parentId || "";
    }
    return ids;
  }

  function automaticActualBeats(line: Artifact): StorylineBeat[] {
    return projectArtifacts
      .filter((item) => item.kind === "chapter" && item.status === "final")
      .filter((item) => linkedStorylinesForOutline(readArtifactMeta(item).sourceOutlineId || "").has(line.id))
      .map((item) => ({ id: `actual-${item.id}`, positionId: readArtifactMeta(item).sourceOutlineId || "", beatType: "progress", planStatus: "actual", summary: `${item.title}已经定稿，故事线在正文中实际发生` }));
  }

  function setLineBeats(line: Artifact, beats: StorylineBeat[]) {
    const updated = { ...line, metadataJson: JSON.stringify({ ...readArtifactMeta(line), lineBeats: beats }) };
    setCurrent(line);setCurrent(()=>updated);
    setNotice("故事线轨道已经更新，正在自动保存……");
  }

  function addLineBeat(line: Artifact) {
    const positionId = beatDraft.positionId || storylinePositions[0]?.id || "";
    if (!positionId || !beatDraft.summary.trim()) {
      setNotice(storylinePositions.length ? "先写清这个节点发生了什么" : "先建立一个分卷、剧情阶段、章节或场景，再给故事线添加位置");
      return;
    }
    const beats = explicitLineBeats(line);
    setLineBeats(line, [...beats, { ...beatDraft, id: crypto.randomUUID(), positionId, summary: beatDraft.summary.trim() }]);
    setBeatDraft({ id: "", positionId, beatType: "progress", planStatus: "planned", summary: "" });
  }

  function changeLineBeat(line: Artifact, beatId: string, patch: Partial<StorylineBeat>) {
    setLineBeats(line, explicitLineBeats(line).map((beat) => beat.id === beatId ? { ...beat, ...patch } : beat));
  }

  function removeLineBeat(line: Artifact, beatId: string) {
    setLineBeats(line, explicitLineBeats(line).filter((beat) => beat.id !== beatId));
  }

  const activeQuestions = session?.questions.filter((question) => ["open", "pending_confirmation"].includes(question.status)) || [];
  const pendingChanges = session?.changes.filter((change) => change.status === "pending") || [];
  const percent = session ? Math.min(100, (session.roundCount / session.roundLimit) * 100) : 0;
  const metadata = readArtifactMeta(current);
  const linkedIds: string[] = metadata.characterIds || [];

  return (
    <section className="outline-workspace">
      {(safeOutline.error||safeOutline.pending.length>0)&&<section role="status"><p>{safeOutline.error||'修改已暂存到本机恢复草稿，离开页面仍会保留。'}</p>{safeOutline.pending.map(e=><div key={e.key}>{e.draft.title} {e.error}<button onClick={()=>safeOutline.recover(e.key)}>找回这份修改</button>{e.error&&<button onClick={()=>void safeOutline.saveCopy(e.key).catch(x=>setNotice(String(x)))}>另存恢复稿</button>}</div>)}<button onClick={()=>void safeOutline.save().catch(e=>setNotice(String(e)))}>重试保存</button></section>}
      <header>
        <div>
          <p className="eyebrow">{project.title} · 按节点共创与确认</p>
          <h1>{preparation==='book'?'全书走向':preparation==='arrangements'?'各卷、各章的安排':'结构大纲'}</h1>
          <span>每个节点单独讨论；工作草稿持续修改，只有作者确认后才成为正式大纲。</span>
        </div>
        <div className="outline-header-actions">
          {!preparation&&<button disabled={busy} onClick={() => setStarterPackOpen((value) => !value)}>AI完整示范链</button>}
          <button className="primary" disabled={busy} onClick={() => openNewNode()}>＋ 新建节点</button>
        </div>
      </header>
      {!preparation&&<TimelinePeek projectId={project.id} scope="outline" />}
      {preparation&&<div className="preparation-scope">{preparation==='book'?'这里只讨论整本书的主要走向，不要求提前想好每卷每章。':'先选择具体的一卷、一章或一条故事线，再接着它的专属讨论。'}{current&&<><br/>当前讨论：{current.title} · {current.status==='confirmed'?'已确认':'工作稿，尚未确认'}</>}</div>}
      {starterPackOpen && <section className="story-starter-pack">
        <header><div><span>完全没想法时，不从空白页开始</span><h2>让AI先走通一条完整示范链</h2><p>它只给一条内部统一的路径：全书 → 第一卷 → 第一阶段 → 核心故事线 → 第一章 → 开场。所有内容都是工作稿。</p></div><button onClick={() => { setStarterPackOpen(false); setStarterPack(null); }}>关闭</button></header>
        {!starterPack ? <div className="starter-pack-entry"><label>你有一点点直觉就写，没有也可以留空<textarea value={starterPackSeed} onChange={(event) => setStarterPackSeed(event.target.value)} placeholder="例如：我只有一个主角——他正义到连敌人都承认。其他内容请先搭一条可以批评的示范链。" /></label><button className="primary" disabled={busy} onClick={generateStarterPack}>{busy ? "正在生成整条示范链……" : "AI先完整示范一条"}</button></div> : <>
          <section className="starter-pack-summary"><div><b>这条示范链的统一方向</b><p>{starterPack.summary}</p></div><aside><span>{starterPack.provider || "AI"}</span><small>{starterPack.model || "当前大纲模型"}</small></aside></section>
          <div className="starter-pack-evidence"><article><b>承接的已确认内容</b>{starterPack.basis.length ? starterPack.basis.map((item) => <span key={item}>· {item}</span>) : <span>· 暂无</span>}</article><article><b>AI临时补充</b>{starterPack.assumptions.length ? starterPack.assumptions.map((item) => <span key={item}>· {item}</span>) : <span>· 没有额外假设</span>}</article><article><b>以后由作者决定</b>{starterPack.decisions.length ? starterPack.decisions.map((item) => <span key={item}>· {item}</span>) : <span>· 暂无阻塞决定</span>}</article></div>
          <div className="starter-pack-chain">{([
            ["book", "全书骨架"], ["volume", "第一卷"], ["phase", "第一剧情阶段"], ["storyline", "核心故事线"], ["chapter", "第一章"], ["scene", "开场场景"],
          ] as const).map(([key, label], index) => <div className="starter-pack-chain-step" key={key}>{index > 0 && <i>↓</i>}<article><span>{label}</span><input value={starterPack[key].title} onChange={(event) => updateStarterPackNode(key, { title: event.target.value })} /><textarea value={starterPack[key].content} onChange={(event) => updateStarterPackNode(key, { content: event.target.value })} />{key === "phase" && <div className="starter-pack-phase"><label>阶段目标<input value={starterPack.phase.stageGoal || ""} onChange={(event) => updateStarterPackNode("phase", { stageGoal: event.target.value })} /></label><label>结束条件<input value={starterPack.phase.exitCondition || ""} onChange={(event) => updateStarterPackNode("phase", { exitCondition: event.target.value })} /></label></div>}</article></div>)}</div>
          <footer className="starter-pack-actions"><label>哪里不满意，可以要求整条重新统一<textarea value={starterPackVariation} onChange={(event) => setStarterPackVariation(event.target.value)} placeholder="例如：不要从阴谋开始；第一阶段改成主角主动参加一次公开审判。" /></label><div><button disabled={busy || !starterPackVariation.trim()} onClick={generateStarterPack}>按反馈重做整条</button><button className="primary" disabled={busy} onClick={adoptStarterPack}>整条放入工作区</button></div><p>如果项目里已有同名节点，会另建“AI示范”版本，不覆盖原内容。</p></footer>
        </>}
      </section>}
      {newNode && <section className="outline-new-panel">
        <header><div><b>新建大纲内容</b><span>选择层级和开始方式，确认前不会生成任何节点。</span></div><button onClick={() => setNewNode(null)}>取消</button></header>
        <div className="outline-new-fields">
          <label>这一项是什么<select value={newNode.nodeType} onChange={(event) => { const nodeType = event.target.value; setNewNode({ ...newNode, nodeType, title: outlineDefaultTitles[nodeType], parentId: defaultParent(nodeType) }); }}>{Object.entries(outlineNodeLabels).filter(([value])=>!preparation||(preparation==='book'?value==='book':value!=='book')).map(([value, label]) => <option value={value} key={value}>{label}</option>)}</select></label>
          <label>名称<input value={newNode.title} onChange={(event) => setNewNode({ ...newNode, title: event.target.value })} /></label>
          {outlineParentTypes[newNode.nodeType].length > 0 && <label>{newNode.nodeType === "storyline" ? "归属范围" : "放在哪个上级下"}<select value={newNode.parentId} onChange={(event) => setNewNode({ ...newNode, parentId: event.target.value })}><option value="">请先选择合适的上级</option>{legalOutlineParents(newNode.nodeType, [...items, ...storylines]).map((item) => <option value={item.id} key={item.id}>{outlineNodeLabels[readArtifactMeta(item).nodeType]} · {item.title}</option>)}</select></label>}
        </div>
        <div className="outline-start-modes">
          <label className={newNode.startMode === "guided" ? "active" : ""}><input type="radio" checked={newNode.startMode === "guided"} onChange={() => setNewNode({ ...newNode, startMode: "guided" })} /><b>和AI一步步讨论</b><span>从当前层级最必要的问题开始。</span></label>
          <label className={newNode.startMode === "ai" ? "active" : ""}><input type="radio" checked={newNode.startMode === "ai"} onChange={() => setNewNode({ ...newNode, startMode: "ai" })} /><b>AI先起草完整一版</b><span>适合完全没想法，先拿到可批评的草案。</span></label>
          <label className={newNode.startMode === "blank" ? "active" : ""}><input type="radio" checked={newNode.startMode === "blank"} onChange={() => setNewNode({ ...newNode, startMode: "blank" })} /><b>空白开始</b><span>直接进入工作稿，自己先写。</span></label>
        </div>
        {newNode.startMode === "ai" && <label className="outline-starter-seed">已有一点想法就写在这里（可以留空）<textarea value={newNode.seed} onChange={(event) => setNewNode({ ...newNode, seed: event.target.value })} placeholder="例如：我只有一个爽点——主角能看见别人谎言的代价。其余请AI先搭一版。" /></label>}
        <footer><span>{outlineParentTypes[newNode.nodeType].length > 0 && !newNode.parentId ? "这个层级需要先有合适的上级；也可以先建立上级骨架。" : `只会建立“${outlineNodeLabels[newNode.nodeType]}”，不会自动把下一层也全部创建。`}</span><button className="primary" disabled={busy || !newNode.title.trim() || (outlineParentTypes[newNode.nodeType].length > 0 && !newNode.parentId)} onClick={createNode}>{busy ? "正在创建……" : "确认创建"}</button></footer>
      </section>}
      <section className="artifact-workflow-card">
        <div><b>现在做什么</b><p>选择一个节点，只讨论这个层级真正缺失的目标、阻力、选择、代价和变化。</p></div>
        <div><b>做到这里就够了</b><p>当前节点能推动人物选择和下一事件，且没有阻塞冲突，就可以集中确认。</p></div>
        <div><b>暂时不用想</b><p>下一层章节数量、逐场动作和精确伏笔落点，都可以等真正写到时再决定。</p></div>
      </section>
      <section className="outline-relationship-map"><div><b>全书骨架</b><span>整本书为什么向前走</span></div><i>→</i><div><b>分卷</b><span>这一卷完成什么变化</span></div><i>→</i><div><b>剧情阶段</b><span>目标达成才结束，不限制章数</span></div><i>→</i><div><b>章节</b><span>一次关键选择造成什么变化</span></div><i>→</i><div><b>场景</b><span>当下行动怎样发生</span></div><aside><b>故事线</b><span>独立存在，可穿过多个层级</span></aside></section>
      <section className="storyline-board-entry"><div><b>故事线可视化轨道</b><span>把每条线何时出现、推进、转折、暂停和回收放在同一张图里，并区分计划与正文实际发生。</span></div><button onClick={() => setStorylineBoardOpen((value) => !value)}>{storylineBoardOpen ? "收起轨道" : "打开故事线轨道"}</button></section>
      {storylineBoardOpen && <section className="storyline-board">
        <header><div><span>横向是故事进程，纵向是不同故事线</span><h2>故事线轨道</h2></div><div className="storyline-legend"><span><i className="planned" />计划</span><span><i className="actual" />正文实际发生</span></div></header>
        {displayedStorylines.length ? <div className="storyline-lanes">{displayedStorylines.map((line) => {
          const explicit = explicitLineBeats(line);
          const actual = automaticActualBeats(line);
          const beats = [...explicit, ...actual].sort((left, right) => (positionOrder.get(left.positionId) ?? 999) - (positionOrder.get(right.positionId) ?? 999));
          const active = current?.id === line.id;
          return <article className={active ? "active" : ""} key={line.id}>
            <button className="storyline-lane-title" onClick={() => setCurrent(line)}><span>{line.status === "confirmed" ? "已确认" : "工作中"}</span><b>{line.title}</b><small>{beats.length} 个节点</small></button>
            <div className="storyline-track"><i />{beats.length ? beats.map((beat) => {
              const position = items.find((item) => item.id === beat.positionId);
              return <button className={`storyline-beat ${beat.planStatus}`} onClick={() => setCurrent(line)} key={beat.id}><span>{beatTypeLabels[beat.beatType]}</span><b>{beat.summary}</b><small>{position?.title || "暂未指定位置"}</small></button>;
            }) : <p>这条线还没有轨道节点。</p>}</div>
            {active && <section className="storyline-beat-editor">
              <header><b>编辑“{line.title}”的轨道节点</b><span>计划可以随写作调整；标记为“正文实际发生”的内容只代表已经写出的事实。</span></header>
              {explicit.length > 0 && <div className="storyline-beat-list">{explicit.map((beat) => <article key={beat.id}>
                <select value={beat.positionId} onChange={(event) => changeLineBeat(line, beat.id, { positionId: event.target.value })}>{storylinePositions.map((item) => <option value={item.id} key={item.id}>{outlineNodeLabels[readArtifactMeta(item).nodeType]} · {item.title}</option>)}</select>
                <select value={beat.beatType} onChange={(event) => changeLineBeat(line, beat.id, { beatType: event.target.value as StorylineBeat["beatType"] })}>{Object.entries(beatTypeLabels).map(([value, label]) => <option value={value} key={value}>{label}</option>)}</select>
                <select value={beat.planStatus} onChange={(event) => changeLineBeat(line, beat.id, { planStatus: event.target.value as StorylineBeat["planStatus"] })}><option value="planned">计划</option><option value="actual">正文实际发生</option></select>
                <input value={beat.summary} onChange={(event) => changeLineBeat(line, beat.id, { summary: event.target.value })} />
                <button className="danger" onClick={() => removeLineBeat(line, beat.id)}>删除</button>
              </article>)}</div>}
              <div className="storyline-beat-add">
                <select value={beatDraft.positionId || storylinePositions[0]?.id || ""} onChange={(event) => setBeatDraft({ ...beatDraft, positionId: event.target.value })}><option value="">选择发生位置</option>{storylinePositions.map((item) => <option value={item.id} key={item.id}>{outlineNodeLabels[readArtifactMeta(item).nodeType]} · {item.title}</option>)}</select>
                <select value={beatDraft.beatType} onChange={(event) => setBeatDraft({ ...beatDraft, beatType: event.target.value as StorylineBeat["beatType"] })}>{Object.entries(beatTypeLabels).map(([value, label]) => <option value={value} key={value}>{label}</option>)}</select>
                <select value={beatDraft.planStatus} onChange={(event) => setBeatDraft({ ...beatDraft, planStatus: event.target.value as StorylineBeat["planStatus"] })}><option value="planned">计划</option><option value="actual">正文实际发生</option></select>
                <input value={beatDraft.summary} onChange={(event) => setBeatDraft({ ...beatDraft, summary: event.target.value })} placeholder="这一节点发生什么变化" />
                <button className="primary" onClick={() => addLineBeat(line)}>＋ 添加节点</button>
              </div>
            </section>}
          </article>;
        })}</div> : <div className="timeline-empty">还没有故事线。先新建一条故事线，或使用“AI完整示范链”。</div>}
      </section>}
      {repairSuggestions.length > 0 && <section className="outline-repair-banner"><div><b>发现 {repairSuggestions.length} 项旧结构需要整理</b><span>包括放错层级或重复的空白节点。先看建议，确认后才会改。</span></div><button onClick={() => setRepairOpen((value) => !value)}>{repairOpen ? "收起建议" : "查看整理建议"}</button></section>}
      {repairOpen && repairSuggestions.length > 0 && <section className="outline-repair-panel"><header><div><b>现有结构整理预览</b><span>移动只改变所属层级；重复空白节点会进回收站，不会永久删除。</span></div><button onClick={() => setRepairOpen(false)}>取消</button></header>{repairSuggestions.map((action) => <article key={`${action.item.id}-${action.kind}`}><span>{action.kind === "trash" ? "移入回收站" : "调整层级"}</span><b>{action.item.title}</b><p>{action.reason}{action.kind === "move" && action.parentId ? `：${[...items, ...storylines].find((item) => item.id === action.parentId)?.title || "正确上级"}` : ""}</p></article>)}<footer><button className="primary" disabled={busy} onClick={applyRepairs}>{busy ? "正在整理……" : "确认并执行这些整理"}</button></footer></section>}
      <div className="outline-layout">
        <aside className="outline-tree">
          <strong>大纲节点</strong>
          <div className="outline-create-grid">
            {Object.entries(outlineNodeLabels).filter(([value]) => value !== "storyline"&&(!preparation||(preparation==='book'?value==='book':value!=='book'))).map(([value, label]) => <button type="button" disabled={busy} onClick={() => openNewNode(value)} key={value}>＋ {label}</button>)}
          </div>
          <div className="artifact-list">
            {items.filter(inScope).map((item) => {
              const meta = readArtifactMeta(item);
              return <button className={current?.id === item.id ? "active" : ""} disabled={busy||!!workingQuestion} onClick={() => setCurrent(item)} key={item.id} style={{ paddingLeft: `${14 + (["book", "volume", "phase", "chapter", "scene"].indexOf(meta.nodeType) + 1) * 9}px` }}>
                <span>{outlineNodeLabels[meta.nodeType] || "故事线"} · {item.status === "confirmed" ? "已确认" : "工作中"}</span>
                <b>{item.title}</b>
                <small>{new Date(item.updatedAt).toLocaleDateString("zh-CN")}</small>
              </button>;
            })}
          </div>
          <section className="outline-storylines" hidden={preparation==='book'}><header><strong>独立故事线</strong><button type="button" disabled={busy} onClick={() => openNewNode("storyline")}>＋ 新建</button></header><p>故事线可以跨卷、章节和场景，不再夹在结构树里。</p>{storylines.length ? storylines.map((item) => <button className={current?.id === item.id ? "active" : ""} onClick={() => setCurrent(item)} key={item.id}><span>{item.status === "confirmed" ? "已确认" : "工作中"}</span><b>{item.title}</b></button>) : <small>还没有故事线</small>}</section>
          {trashedItems.length > 0 && <details className="outline-trash">
            <summary>已删除节点 · {trashedItems.length}</summary>
            {trashedItems.map((item) => <div key={item.id}><span>{item.title}</span><button disabled={busy} onClick={() => restoreBranch(item)}>恢复</button></div>)}
          </details>}
        </aside>
        {current ? <article className="outline-main">
          <div className="outline-node-toolbar">
            <input value={current.title} onChange={(event) => setCurrent(value=>value?{ ...value, title: event.target.value }:value)} />
            <select value={metadata.nodeType || "storyline"} disabled title="层级在创建时确定；如选错，请新建正确层级后移动内容">{Object.entries(outlineNodeLabels).map(([value, label]) => <option value={value} key={value}>{label}</option>)}</select>
            <select value={metadata.parentId || ""} onChange={(event) => updateMetadata({ parentId: event.target.value })}>
              <option value="">{metadata.nodeType === "book" ? "全书根节点" : metadata.nodeType === "storyline" ? "尚未选择归属范围" : "尚未选择上级"}</option>
              {legalOutlineParents(metadata.nodeType || "storyline", [...items, ...storylines], current.id).map((item) => <option value={item.id} key={item.id}>{outlineNodeLabels[readArtifactMeta(item).nodeType]} · {item.title}</option>)}
            </select>
            <button type="button" onClick={saveSnapshot}>保存历史快照</button>
            <button type="button" className="danger" onClick={() => setTrashConfirm(true)}>移到回收站</button>
          </div>
          {trashConfirm && <section className="outline-delete-confirm">
            <div><b>确认移入回收站？</b><span>{branchFrom(current.id).length > 1 ? `“${current.title}”及下面的 ${branchFrom(current.id).length - 1} 个子节点会一起移入，之后可以恢复。` : `“${current.title}”会从大纲树移除，之后可以恢复。`}</span></div>
            <button type="button" onClick={() => setTrashConfirm(false)}>取消</button>
            <button type="button" className="danger" disabled={busy} onClick={trashCurrent}>{busy ? "正在移入……" : "确认移入"}</button>
          </section>}
          {metadata.nodeType === "phase" && <section className="outline-phase-definition"><header><div><b>剧情阶段定义</b><span>AI可以提出，但作者可以完全重写；阶段长度不绑定章节数。</span></div></header><label>这个阶段要推进什么<textarea value={metadata.stageGoal || ""} onChange={(event) => updateMetadata({ stageGoal: event.target.value })} placeholder="例如：主角从怀疑教廷高层，推进到确认先辈已经被污染。" /></label><label>发生什么才算这个阶段结束<textarea value={metadata.exitCondition || ""} onChange={(event) => updateMetadata({ exitCondition: event.target.value })} placeholder="例如：主角亲自取得不可否认的证据，并决定不再服从先辈。" /></label></section>}
          {profiles.length > 0 && <section className="artifact-character-links">
            <b>当前节点的参与人物</b><span>AI只把勾选人物作为当前节点的重点，不会擅自改变其他人物。</span>
            <div>{profiles.map((profile) => <label key={profile.id}><input type="checkbox" checked={linkedIds.includes(profile.id)} onChange={() => updateMetadata({ characterIds: linkedIds.includes(profile.id) ? linkedIds.filter((id) => id !== profile.id) : [...linkedIds, profile.id] })} />{profile.name}</label>)}</div>
          </section>}
          {metadata.nodeType !== "storyline" && storylines.length > 0 && <section className="artifact-character-links outline-line-links">
            <b>穿过当前节点的故事线</b><span>故事线独立存在；勾选后，AI写当前节点时会一起读取它。</span>
            <div>{storylines.map((line) => { const ids: string[] = metadata.storylineIds || []; return <label key={line.id}><input type="checkbox" checked={ids.includes(line.id)} onChange={() => updateMetadata({ storylineIds: ids.includes(line.id) ? ids.filter((id) => id !== line.id) : [...ids, line.id] })} />{line.title}</label>; })}</div>
          </section>}
          {preparation&&<details className="preparation-existing" key={current.id} open><summary>这部分已有的内容 · {current.status==='confirmed'?'已确认':'工作稿'}</summary><pre>{current.content||'尚未填写，可以先在下方讨论。'}</pre></details>}
          {preparation&&!!session?.messages.length&&<details className="preparation-existing"><summary>这部分以前聊过的内容 · {session.messages.length} 条</summary>{session.messages.map(m=><p key={m.id}><b>{m.role==='user'?'你':'AI'}：</b>{m.content}</p>)}</details>}
          <nav className="outline-tabs">
            <button className={tab === "dialogue" ? "active" : ""} onClick={() => setTab("dialogue")}>讨论构思 {activeQuestions.length ? `· ${activeQuestions.length}项待处理` : ""}</button>
            <button className={tab === "draft" ? "active" : ""} onClick={() => setTab("draft")}>大纲正文 · 可直接修改</button>
          </nav>
          {tab === "draft" ? <section className="outline-draft-pane">
            <textarea value={current.content} onChange={(event) => setCurrent(value=>value?{ ...value, content: event.target.value }:value)} placeholder="在这里直接修改当前工作大纲。讨论中采纳的内容会进入这里，但不会自动成为已确认版本。" />
            <div className="outline-history"><b>历史快照</b>{session?.snapshots.length ? session.snapshots.map((snapshot) => <details key={snapshot.id}><summary>{snapshot.title}</summary><pre>{snapshot.content}</pre></details>) : <span>还没有历史快照；只有点击“保存历史快照”才会产生版本。</span>}</div>
          </section> : <section className="outline-dialogue-pane">
            {loading ? <div className="outline-empty">正在载入这个节点的讨论……</div> : session ? <>
              <div className="outline-progress"><div><b>第 {session.sessionNo} 次讨论</b><span>{session.roundCount} / {session.roundLimit} 轮</span></div><i><span style={{ width: `${percent}%` }} /></i><p>{session.status === "active" ? "AI会在当前层已经足够时建议结束，不需要聊满8轮。" : session.stopReason}</p></div>
              <section className="outline-starter-entry"><div><b>完全没想法也可以开始</b><span>AI会读已有设定和上级结构，先给一份仅限“{outlineNodeLabels[metadata.nodeType] || "当前"}”层级的完整草案，不会直接确认。</span></div><input value={starterSeed} onChange={(event) => setStarterSeed(event.target.value)} placeholder="有一点直觉就写；没有可以留空" /><button disabled={busy} onClick={() => generateStarter()}>{busy ? "正在起草……" : "AI先起草一版"}</button></section>
              {starter && <section className="outline-starter-preview">
                <header><div><b>AI起始草案</b><span>{starter.provider || "AI"} · {starter.model || "当前大纲模型"}</span></div><button onClick={() => setStarter(null)}>全部放弃</button></header>
                <p className="outline-starter-summary">{starter.summary}</p>
                {metadata.nodeType === "phase" && (starter.stageGoal || starter.exitCondition) && <div className="outline-starter-evidence"><article><b>AI建议的阶段目标</b><span>{starter.stageGoal || "暂未提出"}</span></article><article><b>AI建议的结束条件</b><span>{starter.exitCondition || "暂未提出"}</span></article></div>}
                <div className="outline-starter-evidence"><article><b>承接的已有内容</b>{starter.basis.length ? starter.basis.map((item) => <span key={item}>· {item}</span>) : <span>· 暂无可承接的已确认资料</span>}</article><article><b>AI临时补充，尚未确认</b>{starter.assumptions.length ? starter.assumptions.map((item) => <span key={item}>· {item}</span>) : <span>· 没有额外假设</span>}</article><article><b>后续由作者决定</b>{starter.decisions.length ? starter.decisions.map((item) => <span key={item}>· {item}</span>) : <span>· 暂无阻塞决定</span>}</article></div>
                <div className="outline-starter-sections">{starter.sections.map((section, index) => <label key={`${section.title}-${index}`}><input type="checkbox" checked={Boolean(starterSelected[index])} onChange={(event) => setStarterSelected((value) => ({ ...value, [index]: event.target.checked }))} /><span><b>{section.title}</b><small>{section.content}</small></span></label>)}</div>
                <label className="outline-starter-rewrite">哪里不满意<input value={starterVariation} onChange={(event) => setStarterVariation(event.target.value)} placeholder="例如：不要靠背叛制造转折；让主角主动选择承担代价" /></label>
                <footer><button disabled={busy || !starterVariation.trim()} onClick={() => generateStarter(current, starterSeed, starterVariation)}>按反馈重写</button><button onClick={() => { setText(`我想继续讨论这份AI草案。我的初步意见是：${starterVariation || "请先从其中最影响主角选择的部分开始，帮我看哪里需要调整。"}`); setStarter(null); }}>继续讨论这份草案</button><button onClick={() => adoptStarter(false)}>只采纳勾选部分</button><button className="primary" onClick={() => adoptStarter(true)}>整份放入工作稿</button></footer>
              </section>}
              {session.lastTurn?.understanding && <article className="outline-understanding"><b>AI对上一轮的理解</b><p>{session.lastTurn.understanding}</p>{session.lastTurn.readyReason && <small>完成度 {session.lastTurn.readinessScore || 0}% · {session.lastTurn.readyReason}</small>}</article>}
              <section className="outline-questions"><header><div><b>当前需要一起解决的问题</b><span>已经回答并确认的问题不会重复出现；不知道也可以让AI给方向。</span></div></header>
                {activeQuestions.length ? activeQuestions.map((question) => <article className={question.status === "pending_confirmation" ? "answered" : ""} key={question.id}>
                  <header><b>{question.question}</b><span>{question.reason}</span></header>
                  {question.status === "pending_confirmation" ? <div className="outline-answer-confirm"><small>{question.question.startsWith("这个问题以前回答过") ? "过去回答" : "你的回答"}：{question.authorAnswer}</small><p>{question.question.startsWith("这个问题以前回答过") ? question.reason : `AI理解：${question.aiUnderstanding || question.authorAnswer}`}</p><button onClick={() => questionAction(question, "confirm")}>{question.question.startsWith("这个问题以前回答过") ? "继续沿用" : "理解正确"}</button><button onClick={() => questionAction(question, "clarify")}>{question.question.startsWith("这个问题以前回答过") ? "修改旧答案" : "需要补充"}</button><button onClick={() => questionAction(question, "defer")}>以后再想</button></div> : <>
                    <textarea value={answers[question.id] || ""} onChange={(event) => setAnswers((value) => ({ ...value, [question.id]: event.target.value }))} placeholder={question.answerHint || "用自己的话回答；不需要使用大纲术语"} />
                    <div className="outline-question-actions"><button disabled={workingQuestion === question.id} onClick={() => rephraseQuestion(question)}>没看懂，换种说法</button><button disabled={workingQuestion === question.id} onClick={() => generateDirections(question)}>没想法，给我几个方向</button><button onClick={() => questionAction(question, "defer")}>这个以后再想</button></div>
                    {question.candidates.filter((candidate) => candidate.status === "active").length > 0 && <div className="outline-directions">{question.candidates.filter((candidate) => candidate.status === "active").map((candidate) => <article key={candidate.id}><b>{candidate.title}</b><p>{candidate.content}</p><div className="outline-direction-basis"><b>与现有设定的关系</b><small>{candidate.impact}</small></div><input value={candidateEdits[candidate.id] || ""} onChange={(event) => setCandidateEdits((value) => ({ ...value, [candidate.id]: event.target.value }))} placeholder="可以写下你要修改的地方" /><button onClick={() => adoptDirection(candidate)}>采用或修改后采用</button></article>)}<input value={candidateFeedback[question.id] || ""} onChange={(event) => setCandidateFeedback((value) => ({ ...value, [question.id]: event.target.value }))} placeholder="都不喜欢的话，说说原因，再换一批" /><button onClick={() => generateDirections(question)}>按反馈换一批</button></div>}
                  </>}
                </article>) : <div className="outline-empty">当前没有必须回答的新问题。你可以自由补充，或者进入集中审阅。</div>}
              </section>
              {session.status === "active" && <form className="outline-compose" onSubmit={(event) => { event.preventDefault(); void runTurn(); }}><label>自由补充或修正<input value={text} onChange={(event) => setText(event.target.value)} placeholder="例如：第二点保留，但主角不是被迫离开，而是主动离开……" /></label><button className="primary" disabled={busy || (!text.trim() && !Object.values(answers).some((value) => value.trim()))}>{busy ? "正在整理……" : "提交本轮回答"}</button></form>}
              {pendingChanges.length > 0 && <section className="outline-changes"><header><div><b>本轮提取出的变化</b><span>逐项编辑和选择；未采纳前不会写进当前大纲。</span></div></header>{pendingChanges.map((change) => { const edit = changeEdits[change.id] || { title: change.title, content: change.content }; return <article key={change.id}><label className="outline-change-check"><input type="checkbox" checked={Boolean(selectedChanges[change.id])} onChange={(event) => setSelectedChanges((value) => ({ ...value, [change.id]: event.target.checked }))} /><span>{change.changeKind === "update" ? "修改" : change.changeKind === "remove" ? "删除" : change.changeKind === "defer" ? "暂缓" : "新增"}</span></label><input value={edit.title} onChange={(event) => setChangeEdits((value) => ({ ...value, [change.id]: { ...edit, title: event.target.value } }))} /><textarea value={edit.content} onChange={(event) => setChangeEdits((value) => ({ ...value, [change.id]: { ...edit, content: event.target.value } }))} />{change.reason && <small>{change.reason}</small>}{change.conflictText && <p className="outline-conflict">冲突：{change.conflictText}</p>}<div><button onClick={() => saveChange(change)}>保存修改</button><button onClick={() => saveChange(change, "deferred")}>暂时保留</button><button onClick={() => saveChange(change, "rejected")}>不采纳</button></div></article>; })}<footer><button disabled={busy} onClick={() => applyChanges(false)}>只采纳选中部分</button>{session.lastTurn?.draftRevision && <button className="primary" disabled={busy} onClick={() => applyChanges(true)}>采纳AI完整建议稿</button>}</footer></section>}
              {session.lastTurn?.draftRevision && <details className="outline-revision"><summary>查看AI整理的完整工作草稿建议</summary><pre>{session.lastTurn.draftRevision}</pre><div><button onClick={() => void runTurn("刚才的完整建议稿不符合我的想法。请保留已经明确认可的内容，换一个实质不同的组织方向，并说明主要差异。")}>不满意，换一个方向</button><button onClick={() => setTab("draft")}>我自己修改当前草稿</button></div></details>}
              <footer className="outline-session-actions">{session.status === "active" ? <button onClick={beginReview}>结束讨论并集中确认</button> : session.status === "review" ? <><button onClick={resumeDiscussion}>返回继续讨论</button><button className="primary" onClick={confirmNode}>确认当前大纲节点</button></> : <><span>这个节点已经由作者确认。</span><button onClick={startSupplement}>新增讨论</button></>}</footer>
            </> : null}
          </section>}
          {notice && <p className="workspace-notice">{notice}</p>}
        </article> : <div className="artifact-welcome"><i>纲</i><h2>选择已有节点，或新建一个节点</h2><p>可以从全书、分卷、章节或一个场景开始，不要求按顺序全部想好。</p></div>}
      </div>
    </section>
  );
}

export function ArtifactWorkspace({
  project,
  module,
}: {
  project: Project;
  module: Exclude<(typeof stages)[number][0], "interview">;
}) {
  const config = moduleConfig[module];
  const [items, setItems] = useState<Artifact[]>([]);
  const safeEditor=useSafeEditor(project.id,module);
  const {current,setCurrent}=safeEditor;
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
  const [writingProgress, setWritingProgress] = useState<WritingProgress | null>(null);
  async function refreshWritingProgress() {
    if (module !== "drafting") return null;
    const value = await invoke<WritingProgress>("get_writing_progress", { projectId: project.id });
    setWritingProgress(value);
    return value;
  }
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
    refreshWritingProgress().catch(() => setWritingProgress(null));
    invoke<CharacterProfile[]>("list_character_profiles", {
      projectId: project.id,
    })
      .then(setProfiles)
      .catch(() => setProfiles([]));
  }, [module]);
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
    let saved:Artifact|null;
    try{saved=await safeEditor.save();}catch(e){setNotice(String(e));return;}
    if(!saved)return;
    setCurrent(saved);
    await refresh(saved.id);
    const progress = await refreshWritingProgress();
    setNotice(progress?.reviewDue ? `已保存到本机；已有 ${progress.chaptersSinceReview} 章新定稿，已达到下一次大纲偏离检查条件` : "已保存到本机");
  }
  async function generate() {
    if (!current && !sourceArtifactId) return;
    setBusy(true);
    setNotice("");
    setPreview(null);
    try {
      const selectedSource = allItems.find((item) => item.id === sourceArtifactId);
      const selectedOutlineChain = (() => {
        if (!selectedSource || selectedSource.kind !== "outline") return selectedSource ? [selectedSource] : [];
        const chain: Artifact[] = [selectedSource];
        const visited = new Set([selectedSource.id]);
        let parentId = readArtifactMeta(selectedSource).parentId || "";
        while (parentId && chain.length < 9 && !visited.has(parentId)) {
          const parent = allItems.find((item) => item.id === parentId && item.kind === "outline");
          if (!parent) break;
          chain.unshift(parent);
          visited.add(parent.id);
          parentId = readArtifactMeta(parent).parentId || "";
        }
        return chain;
      })();
      const selectedSourceText = selectedOutlineChain.length
        ? selectedOutlineChain.map((item) => `【${outlineNodeLabels[readArtifactMeta(item).nodeType] || "大纲"}｜${item.title}｜${item.status}】\n${item.content || "尚未填写"}`).join("\n\n")
        : "未选择";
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
          : `${instruction || config.action}\n\n当前工作层级：${metadata.nodeType ? outlineNodeLabels[metadata.nodeType] || metadata.nodeType : "当前模块"}\n关联人物：${linkedNames.join("、") || "未指定"}\n\n选定承接资料的完整上级链：\n${selectedSourceText}\n\n当前草稿：\n${current?.content || ""}`;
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
          <button className="primary" onClick={() => { setCurrent(blank()); setPreview(null); if (module === "drafting") setSourceArtifactId(""); }}>
            ＋ 新建
          </button>
        </div>
      </header>
      <TimelinePeek projectId={project.id} scope={module} />
      {(safeEditor.error||safeEditor.pending.length>0)&&<section role="status"><p>{safeEditor.error||(safeEditor.pending.some(e=>e.error)?'保存尚未完成，修改仍在本机恢复草稿中。可找回查看或重试。':'修改已暂存到本机恢复草稿，正在写入项目；离开页面仍会保留。')}</p>{safeEditor.pending.map(e=><div key={e.key}><span>{e.draft.title} {e.error||''}</span><button onClick={()=>safeEditor.recover(e.key)}>找回这份修改</button>{e.error&&<button onClick={()=>void safeEditor.saveCopy(e.key).catch(x=>setNotice(String(x)))}>另存恢复稿，不覆盖原稿</button>}</div>)}<button onClick={()=>void safeEditor.retryAll().then(()=>refresh()).catch(e=>setNotice(String(e)))}>重试保存</button></section>}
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
      {module === "drafting" && <CreativeMaintenance key={project.id} projectId={project.id} revisionKey={`${current?.id}-${current?.status}-${current?.content.length}-${writingProgress?.finalChapterCount}`} />}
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
                  if (module === "drafting") setSourceArtifactId(readArtifactMeta(item).sourceOutlineId || "");
                }}
                key={item.id}
                style={module === "outline" ? { paddingLeft: `${12 + (["book", "volume", "phase", "storyline", "chapter", "scene"].indexOf(meta.nodeType) + 1) * 8}px` } : undefined}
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
                  setCurrent(value=>value?{ ...value, title: e.target.value }:value)
                }
              />
              <select
                value={current.status}
                onChange={(e) =>
                  setCurrent(value=>value?{ ...value, status: e.target.value }:value)
                }
              >
                {current.kind === "voice_sample" ? (
                  <option value="source">原始样文</option>
                ) : config.kind === "chapter" ? (
                  <>
                    <option value="draft">初稿</option>
                    <option value="revision">修订稿</option>
                    <option value="final">本章定稿</option>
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
                  onChange={(event) => { setSourceArtifactId(event.target.value); if (module === "drafting") updateMetadata({ sourceOutlineId: event.target.value }); }}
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
                setCurrent(value=>value?{ ...value, content: e.target.value }:value)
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
