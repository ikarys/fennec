/**
 * The pending rule approval. It is a row of the decision bar so the human
 * can allow or refuse the paused call with one click.
 */
import { useState } from 'react';
import type { ApprovalChoice, PendingApproval } from '../../lib/api/sessions';
import { shortPath } from '../../lib/shortPath';
import { DecisionRow } from './DecisionBar';
import { AlertIcon, ClockIcon, KeyIcon, PinIcon, StopIcon } from '../ui/Icons';
import { Button } from '../ui/Button';
import { Select } from '../ui/Field';
import { useLang, useT } from '../../i18n';
import { t, type Lang } from '../../i18n/messages';

function approvalAction(lang: Lang, approval: PendingApproval): string {
  if (approval.kind === 'command' || approval.kind === 'host') return t(lang, 'runAction');
  if (approval.kind === 'tool') return t(lang, 'useAction');
  if (approval.access === 'write') return t(lang, 'writeAction');
  if (approval.access === 'readWrite') return t(lang, 'readWriteAction');
  return t(lang, 'readAction');
}

function sessionScope(
  lang: Lang,
  folder: string,
  kind: PendingApproval['kind']
): { pattern: string; suffix: string | null } {
  const pattern = folder;
  const suffix = kind === 'path' && pattern.endsWith('/') ? t(lang, 'andSubfolders') : null;
  return { pattern, suffix };
}

export function ApprovalDecision({
  approval,
  onAnswer,
  disabled,
  open,
  onToggle
}: {
  approval: PendingApproval;
  onAnswer: (choice: ApprovalChoice, pattern?: string) => void;
  disabled: boolean;
  open: boolean;
  onToggle: () => void;
}) {
  const t = useT();
  const lang = useLang();
  const [folder, setFolder] = useState(approval.pattern);
  const [forCall, setForCall] = useState(approval.callId);
  if (forCall !== approval.callId) {
    setForCall(approval.callId);
    setFolder(approval.pattern);
  }

  const action = approvalAction(lang, approval);
  const scope = sessionScope(lang, folder, approval.kind);
  const onceButton = (
    <Button
      type="button"
      variant="primary"
      size="sm"
      disabled={disabled}
      title={t('onceTitle')}
      onClick={() => onAnswer('once')}
    >
      {approval.kind === 'host' ? t('runOnce') : t('once')}
    </Button>
  );

  return (
    <DecisionRow
      icon={<KeyIcon className="h-3.5 w-3.5" />}
      title={<span className="font-mono">{approval.kind === 'path' ? shortPath(approval.subject) : approval.subject}</span>}
      meta={
        approval.irreversible
          ? `${t('approvalBadge')} · ${t('irreversibleMeta')}`
          : approval.kind === 'host'
            ? `${t('approvalBadge')} · ${t('hostMeta')}`
            : `${t('approvalBadge')} · ${action}`
      }
      primary={onceButton}
      open={open}
      onToggle={onToggle}
      onEnter={disabled ? undefined : () => onAnswer('once')}
      footer={
        <>
          <span className="flex-1" />
          <Button
            type="button"
            variant="danger"
            size="sm"
            iconOnly
            disabled={disabled}
            aria-label={t('never')}
            title={t('neverTitle', { scope: folder !== approval.pattern ? folder : approval.subject })}
            onClick={() => onAnswer('never', folder !== approval.pattern ? folder : undefined)}
          >
            <StopIcon className="h-3.5 w-3.5" />
          </Button>
          {!approval.onceOnly && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              iconOnly
              disabled={disabled}
              aria-label={t('always')}
              title={t('alwaysTitle')}
              onClick={() => onAnswer('always', folder !== approval.pattern ? folder : undefined)}
            >
              <PinIcon className="h-3.5 w-3.5" />
            </Button>
          )}
          {!approval.onceOnly && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              iconOnly
              disabled={disabled}
              aria-label={t('session')}
              title={t('sessionTitle', { scope: scope.pattern + (scope.suffix ?? '') })}
              onClick={() => onAnswer('session', folder !== approval.pattern ? folder : undefined)}
            >
              <ClockIcon className="h-3.5 w-3.5" />
            </Button>
          )}
          {onceButton}
        </>
      }
    >
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-muted">{action}</span>
        <span className="font-mono text-text break-all" title={approval.subject}>
          {approval.subject}
        </span>
      </div>
      {approval.kind === 'host' && (
        <div className="mt-2 flex items-start gap-2 rounded-md border border-attention/40 bg-attention-soft px-2.5 py-1.5 text-xs text-attention">
          <AlertIcon className="mt-px h-3.5 w-3.5 shrink-0" />
          {t('hostWarning')}
        </div>
      )}
      {approval.irreversible && (
        <div className="mt-2 flex items-start gap-2 rounded-md border border-err/40 bg-err-soft px-2.5 py-1.5 text-xs text-err">
          <AlertIcon className="mt-px h-3.5 w-3.5 shrink-0" />
          {t('irreversibleWarning', { act: approval.irreversible })}
        </div>
      )}
      {approval.kind === 'host' && (
        <div className="mt-2 text-xs">
          <span className="text-muted">{t('hostReasonLabel')}</span> <span className="text-text">{approval.reason ?? t('hostNoReason')}</span>
        </div>
      )}
      {approval.folders.length > 1 && (
        <div className="mt-2 flex items-center gap-2">
          <span className="text-xs text-muted">{t('folderScopeLabel')}</span>
          <Select
            aria-label={t('folderScopeLabel')}
            title={t('folderScopeLabel')}
            className="font-mono text-xs"
            disabled={disabled}
            value={folder}
            onChange={(event) => setFolder(event.target.value)}
          >
            {approval.folders.map((candidate) => (
              <option key={candidate} value={candidate}>
                {shortPath(candidate)}
              </option>
            ))}
          </Select>
        </div>
      )}
    </DecisionRow>
  );
}
