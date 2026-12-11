import type { ThreadItem } from '../../lib/fold';
import { Badge } from '../ui/Badge';
import { Card } from '../ui/Card';
import { TerminalIcon } from '../ui/Icons';
import { CopyButton } from './CopyButton';
import { useT } from '../../i18n';

type ShellItem = Extract<ThreadItem, { kind: 'shell' }>;

/** A command the human ran with `!`: on their side of the thread, its report as fennec recorded it. */
export function ShellRunCard({ item }: { item: ShellItem }) {
  const t = useT();
  return (
    <Card className="group w-full max-w-[85%] self-end overflow-hidden border-accent/30">
      <div className="flex min-h-10 items-center gap-2.5 bg-accent-soft px-3">
        <TerminalIcon className="h-[15px] w-[15px] shrink-0 text-accent-strong" />
        <span title={item.command} className="min-w-0 grow truncate font-mono text-xs text-text">
          $ {item.command}
        </span>
        <span className="opacity-0 transition-opacity group-hover:opacity-100 focus-within:opacity-100">
          <CopyButton text={item.command} />
        </span>
        <Badge tone="accent" className="shrink-0" title={t('shellRanTitle')}>
          {t('shellRanBy')}
        </Badge>
        {item.exitCode != null && (
          <Badge tone={item.exitCode === 0 ? 'ok' : 'err'} className="shrink-0">
            {t('verifiedExit', { code: item.exitCode })}
          </Badge>
        )}
      </div>
      <pre className="max-h-80 overflow-auto border-t border-border bg-code p-2.5 font-mono text-xs whitespace-pre">
        {item.output || t('noOutput')}
      </pre>
    </Card>
  );
}
