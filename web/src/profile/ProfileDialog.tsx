import { useEffect, useState } from "react";
import { getProfile } from "../api/client";
import type { Gpu, Load, Profile, Sample, Timing } from "../api/types";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { plural } from "../ui/text";
import { Meter } from "./Meter";
import "./profile.css";

/** Props for ProfileDialog. */
export interface ProfileDialogProps {
  /** Called when the dialog closes. */
  onClose: () => void;
}

/** Formats a memory size in MB as MB or GB. */
export function formatMemory(mb: number): string {
  if (mb < 1024) {
    return `${Math.round(mb)} MB`;
  }
  return `${(mb / 1024).toFixed(1)} GB`;
}

/** Formats a duration in ms as ms or seconds. */
export function formatDuration(ms: number): string {
  if (ms < 1000) {
    return `${Math.round(ms)} ms`;
  }
  return `${(ms / 1000).toFixed(1)} s`;
}

/** Formats a CPU percent as a whole percent. */
export function formatCpu(percent: number): string {
  return `${Math.round(percent)}%`;
}

/** The largest value in a list, at least 1, for a sparkline scale. */
function maxOf(values: number[]): number {
  return values.length > 0 ? Math.max(1, ...values) : 1;
}

/** Props for LoadSection. */
interface LoadSectionProps {
  /** Heading for the group. */
  title: string;
  /** Latest reading for the group. */
  load: Load;
  /** History for the group, oldest first. */
  history: Load[];
  /** Whether to show the process count. */
  showProcesses?: boolean;
}

/** CPU and memory for one load source, with an optional process count. */
function LoadSection({ title, load, history, showProcesses }: LoadSectionProps) {
  return (
    <section className="profile-group" aria-label={title}>
      <h3 className="profile-group-title">{title}</h3>
      <Meter
        label="CPU"
        value={formatCpu(load.cpu_percent)}
        values={history.map((entry) => entry.cpu_percent)}
        max={100}
      />
      <Meter
        label="Memory"
        value={formatMemory(load.memory_mb)}
        values={history.map((entry) => entry.memory_mb)}
        max={maxOf(history.map((entry) => entry.memory_mb))}
      />
      {showProcesses && (
        <p className="profile-count">{plural(load.processes, "process")}</p>
      )}
    </section>
  );
}

/** Props for MachineSection. */
interface MachineSectionProps {
  /** Latest sample. */
  last: Sample;
  /** All samples, oldest first. */
  samples: Sample[];
}

/** Machine memory used against the total. */
function MachineSection({ last, samples }: MachineSectionProps) {
  return (
    <section className="profile-group" aria-label="Machine memory">
      <h3 className="profile-group-title">Machine memory</h3>
      <Meter
        label="Used"
        value={`${formatMemory(last.memory_used_mb)} of ${formatMemory(last.memory_total_mb)}`}
        values={samples.map((sample) => sample.memory_used_mb)}
        max={last.memory_total_mb > 0 ? last.memory_total_mb : 1}
      />
    </section>
  );
}

/** Props for GpuLine. */
interface GpuLineProps {
  /** Latest reading for the graphics processor. */
  gpu: Gpu;
  /** All samples, oldest first. */
  samples: Sample[];
}

/** One graphics processor as a meter. */
function GpuLine({ gpu, samples }: GpuLineProps) {
  const values = samples.map(
    (sample) => sample.gpus.find((entry) => entry.name === gpu.name)?.percent ?? 0,
  );
  return (
    <Meter
      label={gpu.name}
      value={`${formatCpu(gpu.percent)} · ${formatMemory(gpu.memory_mb)} of ${formatMemory(gpu.memory_total_mb)}`}
      values={values}
      max={100}
    />
  );
}

/** Props for TimingsTable. */
interface TimingsTableProps {
  /** Timings as sent, longest total first. */
  timings: Timing[];
}

/** Timings as a table, in the order sent. */
function TimingsTable({ timings }: TimingsTableProps) {
  return (
    <section className="profile-timings">
      <h3 className="profile-timings-title">Time spent</h3>
      <table className="profile-table">
        <thead>
          <tr>
            <th scope="col">Name</th>
            <th scope="col">Times</th>
            <th scope="col">Mean</th>
            <th scope="col">Longest</th>
            <th scope="col">Total</th>
          </tr>
        </thead>
        <tbody>
          {timings.map((timing, index) => (
            <tr key={`${timing.name}-${index}`}>
              <td>{timing.name}</td>
              <td>{plural(timing.count, "time")}</td>
              <td>{formatDuration(timing.mean_ms)}</td>
              <td>{formatDuration(timing.max_ms)}</td>
              <td>{formatDuration(timing.total_ms)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

/** Shows machine use and timings, refreshed every two seconds. */
export function ProfileDialog({ onClose }: ProfileDialogProps) {
  const [profile, setProfile] = useState<Profile | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let alive = true;
    const load = async (): Promise<void> => {
      try {
        const next = await getProfile();
        if (!alive) {
          return;
        }
        setFailed(false);
        setProfile(next);
      } catch {
        if (!alive) {
          return;
        }
        setFailed(true);
      }
    };
    void load();
    const timer = setInterval(() => {
      void load();
    }, 2000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, []);

  const last =
    profile && profile.samples.length > 0
      ? profile.samples[profile.samples.length - 1]
      : undefined;

  return (
    <Dialog title="Profile" onClose={onClose}>
      <div className="profile">
        {failed && (
          <p className="profile-error" role="alert">
            The figures cannot be read
          </p>
        )}
        {!last && !failed && <p className="profile-reading">Reading the figures…</p>}
        {last && profile && (
          <>
            <div className="profile-meters">
              <LoadSection
                title="Fennec"
                load={last.fennec}
                history={profile.samples.map((sample) => sample.fennec)}
              />
              <LoadSection
                title="Agent and its programs"
                load={last.engine}
                history={profile.samples.map((sample) => sample.engine)}
                showProcesses
              />
              <MachineSection last={last} samples={profile.samples} />
              {last.gpus.length > 0 && (
                <div className="profile-gpus">
                  {last.gpus.map((gpu) => (
                    <GpuLine key={gpu.name} gpu={gpu} samples={profile.samples} />
                  ))}
                </div>
              )}
            </div>
            <p className="profile-note">100% is one core</p>
          </>
        )}
        {profile && <TimingsTable timings={profile.timings} />}
        <div className="profile-actions">
          <Button kind="plain" onPress={onClose}>
            Close
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
