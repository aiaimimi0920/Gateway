import { Badge, Button, Notice } from "@neuro/ui";
import type { ConsoleCredentialProbeResult, ConsoleProviderProbeRequest } from "../../api/contracts/credentials";

type FlowData = NonNullable<ConsoleCredentialProbeResult["flowWeb"]>;
type Videos = Extract<FlowData, { kind: "videos" }>;
type Translate = (zh: string, en: string) => string;
export type TaskIntent = Exclude<NonNullable<ConsoleProviderProbeRequest["flowRead"]>, "credits" | "models">;

type Props = {
  data: Extract<FlowData, { kind: "projects" | "videos" }>;
  intent: TaskIntent;
  projectTitle?: string;
  readTasks(intent: TaskIntent, projectTitle?: string): void;
  canRead: boolean;
  t: Translate;
};

const mono = { fontFamily: "var(--nt-font-mono)" };

function VideoStatus({ video, t }: { video: Videos["videos"][number]; t: Translate }) {
  const labels = {
    running: t("处理中", "In progress"),
    completed: t("已完成", "Completed"),
    failed: t("失败", "Failed"),
    unknown: t("状态未知", "Unknown status"),
  };
  const tones = { running: "info", completed: "success", failed: "danger", unknown: undefined } as const;
  return <>
    <Badge tone={tones[video.status]}>{labels[video.status]}</Badge>
    {video.createdAt ? (
      <time dateTime={video.createdAt}>{new Date(video.createdAt).toLocaleString()}</time>
    ) : null}
  </>;
}

export function matchesTask(data: FlowData, intent: TaskIntent) {
  if (intent === "projects") return data.kind === "projects";
  if (data.kind !== "videos") return false;
  if ("videos" in intent) return data.projectId === intent.videos;
  const single = intent.video;
  return data.projectId === single.projectId && !data.truncated && data.videos.length <= 1
    && data.videos.every(video => video.mediaId === single.mediaId);
}

export function FlowWebTasksPanel({ data, intent, projectTitle, canRead, readTasks, t }: Props) {
  if (data.kind === "projects") {
    return <section className="nt-flow-task-panel">
      <h3>{t("项目列表", "Projects")} · {data.projects.length}{data.truncated ? "+" : ""}</h3>
      {!data.projects.length ? <p>{t("暂无项目", "No projects")}</p> : null}
      <div className="nt-test-cases">
        {data.projects.map(project => (
          <article key={project.id}>
            <div className="nt-test-case-heading">
              <strong style={project.title ? undefined : mono}>{project.title ?? project.id}</strong>
              <Button compact disabled={!canRead} onClick={() => readTasks({ videos: project.id }, project.title)}>
                {t("查询视频任务", "Check video tasks")}
              </Button>
            </div>
            {project.title ? <small style={mono}>{project.id}</small> : null}
          </article>
        ))}
      </div>
    </section>;
  }

  const single = typeof intent === "object" && "video" in intent ? intent.video : undefined;
  const projectLabel = projectTitle ?? data.projectId;
  const breadcrumb = `${t("项目", "Projects")} › ${projectLabel}`;
  if (single) {
    const video = data.videos[0];
    return <section className="nt-flow-task-panel">
      <div className="nt-test-case-heading">
        <h3>{breadcrumb} › {t("任务详情", "Task details")}</h3>
        <Button compact variant="quiet" disabled={!canRead}
          onClick={() => readTasks({ videos: data.projectId }, projectTitle)}>
          {t("返回列表", "Back to list")}
        </Button>
      </div>
      <article className="nt-flow-task-detail">
        {video ? <VideoStatus video={video} t={t} /> : (
          <Notice>{t("本次未查到此任务，无法判断是否完成或失败。", "Task not found in this snapshot. Its outcome is unknown.")}</Notice>
        )}
        <p style={mono}>{t("项目 ID", "Project ID")} · {data.projectId}</p>
        <p style={mono}>{t("媒体 ID", "Media ID")} · {single.mediaId}</p>
      </article>
    </section>;
  }

  return <section className="nt-flow-task-panel">
    <div className="nt-test-case-heading">
      <h3>{breadcrumb} ({data.videos.length}{data.truncated ? "+" : ""})</h3>
      <Button compact variant="quiet" disabled={!canRead} onClick={() => readTasks("projects")}>
        {t("返回项目", "Back to projects")}
      </Button>
    </div>
    {!data.videos.length ? <p>{t("本次未查到可识别的视频任务。", "No identifiable video tasks returned.")}</p> : null}
    <div className="nt-test-cases">
      {data.videos.map(video => (
        <article key={video.mediaId}>
          <div className="nt-test-case-heading">
            <VideoStatus video={video} t={t} />
            <Button compact disabled={!canRead}
              onClick={() => readTasks({ video: { projectId: data.projectId, mediaId: video.mediaId } }, projectTitle)}>
              {t("单独查看", "View task")}
            </Button>
          </div>
          <p style={mono}>{t("媒体 ID", "Media ID")} · {video.mediaId}</p>
        </article>
      ))}
    </div>
  </section>;
}
