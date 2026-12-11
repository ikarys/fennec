import type { WorkflowSummary } from "../../lib/workflow";
import { useCallback, useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import type {
  Agent,
  AttachmentInput,
  McpSessionView,
  ModelChoice,
  ModelChoices,
  ModelRef,
  ReasoningEffort,
  SlashCommand,
} from "../../lib/api";
import { IMAGE_TYPES } from "../../lib/attachments";
import {
  CloseIcon,
  PauseIcon,
  PaperclipIcon,
  SendIcon,
  StopIcon,
  TerminalIcon,
} from "../ui/Icons";
import { matchCommands, SlashMenu } from "./SlashMenu";
import { IntentPicker } from "./IntentPicker";
import { McpPicker } from "./McpPicker";
import { ModelPicker, modelShortName } from "./ModelPicker";
import { EffortPicker } from "./EffortPicker";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import type { WorkflowSelection } from "../workflow/session/workflowSelection";
import { useT } from "../../i18n";
import { Card } from "../ui/Card";
import { Switch } from "../ui/Switch";
import { useDismissable } from "../../hooks/useDismissable";

interface ComposerProps {
  text: string;
  onTextChange: (text: string) => void;
  onSend: () => void;
  onStop: () => void;
  /** Set while a workflow run works: pause it at its next edge. */
  onPause?: () => void;
  pauseRequested?: boolean;
  running: boolean;
  currentModel: ModelChoice | null;
  modelChoices: ModelChoices | null;
  onModelChange?: (ref: ModelRef) => void;
  effort?: ReasoningEffort | null;
  acceptedEfforts?: ReasoningEffort[];
  defaultEffort?: ReasoningEffort | null;
  onEffortChange?: (effort: ReasoningEffort | null) => void;
  error: string | null;
  textareaRef: RefObject<HTMLTextAreaElement | null>;
  placeholder?: string;
  commands?: SlashCommand[];
  agents?: Agent[];
  mode?: string | null;
  onModeChange?: (id: string) => void;
  attachments?: AttachmentInput[];
  onAttach?: (files: File[]) => void;
  onRemoveAttachment?: (index: number) => void;
  workflows?: WorkflowSummary[];
  workflowSelection?: WorkflowSelection;
  onWorkflowSelectionChange?: (selection: WorkflowSelection) => void;
  mcpView?: McpSessionView | null;
  onMcpToggle?: (name: string, active: boolean) => void;
  contextTokens?: string | null;
  /** The text is a `!` command: it runs on the host (`run`), or needs an open session first. */
  shellMode?: ShellMode | null;
}

export type ShellMode = "run" | "needsSession";

export function Composer({
  text,
  onTextChange,
  onSend,
  onStop,
  onPause,
  pauseRequested,
  running,
  currentModel,
  modelChoices,
  onModelChange,
  effort,
  acceptedEfforts,
  defaultEffort,
  onEffortChange,
  error,
  textareaRef,
  placeholder,
  shellMode = null,
  commands,
  agents,
  mode,
  onModeChange,
  attachments,
  onAttach,
  onRemoveAttachment,
  workflows,
  workflowSelection,
  onWorkflowSelectionChange,
  mcpView,
  onMcpToggle,
  contextTokens,
}: ComposerProps) {
  const [selected, setSelected] = useState(0);
  const [dismissed, setDismissed] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const settingsRef = useRef<HTMLDivElement>(null);
  const closeSettings = useCallback(() => setSettingsOpen(false), []);
  useDismissable(settingsOpen, settingsRef, closeSettings);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const t = useT();
  const matches = matchCommands(text, commands ?? []);
  const menuOpen = matches.length > 0 && !dismissed;
  const matchKey = matches.map((command) => command.name).join("\n");
  const stepByStepAvailable = Boolean(workflowSelection?.workflowId && onWorkflowSelectionChange);
  const settingsAvailable = Boolean((mcpView && onMcpToggle) || onEffortChange || stepByStepAvailable);

  useEffect(() => {
    setDismissed(false);
  }, [text]);

  // The box grows with the text, up to its max height, then scrolls.
  useEffect(() => {
    const element = textareaRef.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${element.scrollHeight}px`;
  }, [text, textareaRef]);

  useEffect(() => {
    setSelected(0);
  }, [matchKey]);

  function selectCommand(index: number) {
    const command = matches[index];
    if (command) {
      onTextChange(`/${command.name} `);
    }
  }

  const canSend = running
    ? text.trim().length > 0 && !(attachments?.length)
    : text.trim().length > 0 || (attachments?.length ?? 0) > 0;

  function handleFileChange(event: React.ChangeEvent<HTMLInputElement>) {
    const files = event.target.files;
    if (files && files.length > 0) {
      onAttach?.([...files]);
    }
    event.target.value = "";
  }

  function handlePaste(event: React.ClipboardEvent<HTMLTextAreaElement>) {
    if (!onAttach) return;
    const files = event.clipboardData?.files;
    if (files && files.length > 0) {
      event.preventDefault();
      onAttach([...files]);
    }
  }

  function handleDrop(event: React.DragEvent<HTMLDivElement>) {
    if (!onAttach) return;
    event.preventDefault();
    const files = event.dataTransfer?.files;
    if (files && files.length > 0) {
      onAttach([...files]);
    }
  }

  function handleDragOver(event: React.DragEvent<HTMLDivElement>) {
    if (!onAttach) return;
    event.preventDefault();
  }

  return (
    <div className="px-6 pt-2 pb-4">
      <div
        className={`mx-auto max-w-page rounded-lg border bg-panel shadow-float transition-[border-color,box-shadow] focus-within:ring-4 ${shellMode ? "border-attention focus-within:border-attention focus-within:ring-attention/15" : "border-border-strong focus-within:border-accent focus-within:ring-accent-soft"}`}
        onDragOver={handleDragOver}
        onDrop={handleDrop}
      >
        {menuOpen && (
          <SlashMenu
            commands={matches}
            selected={selected}
            onSelect={selectCommand}
          />
        )}
        <label
          htmlFor="prompt"
          className="absolute h-px w-px overflow-hidden clip-[rect(0_0_0_0)]"
        >
          {t("composerLabel")}
        </label>
        {attachments && attachments.length > 0 && (
          <div className="flex flex-wrap gap-2 px-3.5 pt-3">
            {attachments.map((a, i) => (
              <div key={i} className="relative h-14 w-14">
                <img
                  src={a.data}
                  alt={a.filename}
                  className="h-14 w-14 rounded-lg border border-border object-cover"
                />
                <button
                  type="button"
                  aria-label={t("removeAttachment", { name: a.filename })}
                  onClick={() => onRemoveAttachment?.(i)}
                  className="absolute -right-1.5 -top-1.5 flex h-4 w-4 items-center justify-center rounded-full border border-border-strong bg-bg text-muted hover:text-text"
                >
                  <CloseIcon className="h-2.5 w-2.5" />
                </button>
              </div>
            ))}
          </div>
        )}
        {shellMode && (
          <div className="flex items-center gap-2 rounded-t-lg border-b border-attention/30 bg-attention-soft px-4 py-1.5 text-xs text-attention">
            <Badge tone="attention" appearance="pill">
              <TerminalIcon className="h-3 w-3" />
              {t("shellBadge")}
            </Badge>
            {shellMode === "run" ? t("shellMode") : t("shellNeedsSession")}
          </div>
        )}
        {/* The text is the primary surface; send sits beside it so the options below never move it. */}
        <div className="flex items-start gap-3 py-2.5 pr-2.5 pl-4">
          <textarea
            id="prompt"
            ref={textareaRef}
            rows={2}
            value={text}
            onChange={(event) => onTextChange(event.target.value)}
            onPaste={handlePaste}
            onKeyDown={(event) => {
              if (menuOpen) {
                if (event.key === "ArrowDown") {
                  event.preventDefault();
                  setSelected((current) =>
                    Math.min(current + 1, matches.length - 1),
                  );
                  return;
                }
                if (event.key === "ArrowUp") {
                  event.preventDefault();
                  setSelected((current) => Math.max(current - 1, 0));
                  return;
                }
                if (event.key === "Enter" || event.key === "Tab") {
                  event.preventDefault();
                  selectCommand(selected);
                  return;
                }
                if (event.key === "Escape") {
                  event.preventDefault();
                  setDismissed(true);
                  return;
                }
              }
              if (event.key === "Enter" && !event.shiftKey) {
                event.preventDefault();
                onSend();
              }
            }}
            placeholder={
              placeholder ??
              t("composerPlaceholder")
            }
            className={`max-h-60 min-w-0 grow resize-none bg-transparent py-1.5 leading-relaxed outline-none placeholder:text-faint ${shellMode ? "font-mono" : ""}`}
          />
          {running && onPause && (
            <Button
              variant="secondary"
              size="lg"
              iconOnly
              aria-label={t("pause")}
              title={
                pauseRequested
                  ? t("pauseRequested")
                  : t("pauseAfterStep")
              }
              disabled={pauseRequested}
              onClick={onPause}
            >
              <PauseIcon className="h-4 w-4" />
            </Button>
          )}
          {running && (
            <Button
              variant="danger"
              size="lg"
              iconOnly
              aria-label={t("stop")}
              title={t("stopTurn")}
              onClick={onStop}
            >
              <StopIcon className="h-4 w-4" />
            </Button>
          )}
          <Button
            variant={running ? "secondary" : "primary"}
            size="lg"
            iconOnly
            aria-label={shellMode ? t("shellRun") : running ? t("queue") : t("send")}
            title={
              shellMode
                ? t("shellRun")
                : running
                  ? t("queueTitle")
                  : t("sendTitle")
            }
            onClick={onSend}
            disabled={!canSend}
          >
            {shellMode ? (
              <TerminalIcon className="h-[18px] w-[18px]" />
            ) : (
              <SendIcon className="h-[18px] w-[18px]" />
            )}
          </Button>
        </div>
        {/* Left: what will run. Right: what it runs on. */}
        <div className="flex flex-wrap items-center gap-1 rounded-b-2xl border-t border-border bg-bg/60 px-2 py-1.5">
          {onAttach && (
            <>
              <Button
                variant="ghost"
                iconOnly
                aria-label={t("attachImage")}
                title={t("attachImageTitle")}
                onClick={() => fileInputRef.current?.click()}
              >
                <PaperclipIcon className="h-3.5 w-3.5" />
              </Button>
              <input
                ref={fileInputRef}
                type="file"
                multiple
                accept={IMAGE_TYPES.join(",")}
                className="hidden"
                onChange={handleFileChange}
              />
            </>
          )}
          {agents && onModeChange && workflows && workflowSelection && onWorkflowSelectionChange && (
            <IntentPicker
              agents={agents}
              mode={mode ?? null}
              onModeChange={onModeChange}
              workflows={workflows}
              selection={workflowSelection}
              onWorkflowSelectionChange={onWorkflowSelectionChange}
            />
          )}
          <div className="ml-auto flex items-center gap-1.5 px-1.5 text-xs text-muted">
            {settingsAvailable && (
              <div ref={settingsRef} className="relative">
                <Button
                  variant="ghost"
                  iconOnly
                  aria-label={t("composerMoreSettings")}
                  title={t("composerMoreSettings")}
                  aria-expanded={settingsOpen}
                  onClick={() => setSettingsOpen((value) => !value)}
                >
                  ⋯
                </Button>
                {settingsOpen && (
                  <Card className="absolute bottom-full right-0 z-20 mb-1 w-96 p-2">
                    {workflowSelection?.workflowId && onWorkflowSelectionChange && (
                      <div className="flex items-center justify-between gap-2 px-1.5 py-1 text-sm">
                        <span className="flex flex-col">
                          <span>{t("workflowPickerStepByStepLabel")}</span>
                          <span className="text-xs text-muted">{t("workflowPickerStepByStepHint")}</span>
                        </span>
                        <Switch
                          checked={workflowSelection.stepByStep}
                          onChange={(on) => onWorkflowSelectionChange({ ...workflowSelection, stepByStep: on })}
                          label={t("workflowPickerStepByStepLabel")}
                        />
                      </div>
                    )}
                    {onEffortChange && (
                      <div className="flex items-center justify-between gap-2 px-1.5 py-1 text-sm">
                        <span className="flex flex-col">
                          <span>{t("sessionEffort")}</span>
                          <span className="text-xs text-muted">{t("composerEffortHint")}</span>
                        </span>
                        <EffortPicker
                          effort={effort ?? null}
                          accepted={acceptedEfforts ?? []}
                          defaultEffort={defaultEffort ?? null}
                          contextTokens={contextTokens}
                          onChange={onEffortChange}
                        />
                      </div>
                    )}
                    {mcpView && onMcpToggle && (
                      <div className="flex items-center justify-between gap-2 px-1.5 py-1 text-sm">
                        <span className="flex flex-col">
                          <span>{t("composerTools")}</span>
                          <span className="text-xs text-muted">{t("composerToolsHint")}</span>
                        </span>
                        <McpPicker
                          view={mcpView}
                          onToggle={onMcpToggle}
                          contextTokens={contextTokens}
                        />
                      </div>
                    )}
                  </Card>
                )}
              </div>
            )}
            {onModelChange ? (
              <ModelPicker
                current={currentModel}
                choices={modelChoices}
                onChange={onModelChange}
              />
            ) : (
              <span>
                {currentModel ? modelShortName(currentModel.model) : "…"}
              </span>
            )}
          </div>
        </div>
        {error && <div className="px-3 pb-2 text-xs text-err">{error}</div>}
      </div>
    </div>
  );
}
