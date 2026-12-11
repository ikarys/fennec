// Renders the undo control shown on a write_file / edit_file tool card.
import { useState } from 'react';
import type { ToolCallView } from '../../lib/threadView';
import { undoToolCall } from '../../lib/api/sessions';
import { useT } from '../../i18n';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { ReplayIcon } from '../ui/Icons';
import { useCanvasSession } from '../canvas/CanvasContext';

export function UndoAction({ tool }: { tool: ToolCallView }) {
  const t = useT();
  const sessionId = useCanvasSession();
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function confirm() {
    if (busy || !sessionId) return;
    setBusy(true);
    setError(null);
    try {
      await undoToolCall(sessionId, tool.id);
      setConfirmOpen(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : t('unknownError'));
      setConfirmOpen(false);
    } finally {
      setBusy(false);
    }
  }

  if (tool.undone) {
    return (
      <Badge tone="ok" className="shrink-0" title={t('undoneTitle')}>
        {t('verifiedUndone')}
      </Badge>
    );
  }

  if (tool.undo === 'tooLarge') {
    return (
      <span
        className="shrink-0 text-xs whitespace-nowrap text-muted"
        title={t('cannotUndoTitle')}
      >
        {t('cannotUndo')}
      </span>
    );
  }

  if (tool.undo === 'available' && tool.status === 'success' && sessionId) {
    return (
      <>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          iconOnly
          className="shrink-0"
          title={t('undoTitle')}
          aria-label={t('undoTitle')}
          disabled={busy}
          onClick={(event) => {
            event.stopPropagation();
            setConfirmOpen(true);
          }}
        >
          <ReplayIcon className="h-4 w-4" />
        </Button>
        <ConfirmDialog
          open={confirmOpen}
          title={t('undoConfirmTitle')}
          body={t('undoTitle')}
          confirmLabel={t('undo')}
          onConfirm={confirm}
          onCancel={() => setConfirmOpen(false)}
        />
        {error && (
          <span className="shrink-0 text-xs text-err" title={error}>
            ✗
          </span>
        )}
      </>
    );
  }

  return null;
}
