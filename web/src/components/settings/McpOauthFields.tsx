// The registered OAuth client of an http MCP server: folded until one value is set.
import { useState } from 'react';
import { TextInput } from '../ui/Field';
import { ChevronRightIcon } from '../ui/Icons';
import type { McpOauthClient } from '../../lib/api';
import { useT } from '../../i18n';

export function McpOauthFields({
  index,
  oauth,
  onChange
}: {
  index: number;
  oauth: McpOauthClient | null | undefined;
  onChange: (oauth: McpOauthClient) => void;
}) {
  const t = useT();
  // Opened once when a value is set: the state keeps it open while the human types.
  const [open, setOpen] = useState(() =>
    Boolean(oauth?.clientId || oauth?.redirectUri || oauth?.scope)
  );
  const set = (patch: Partial<McpOauthClient>) => onChange({ ...oauth, ...patch });
  const clientIdId = `mcp-oauth-${index}-client-id`;
  const redirectId = `mcp-oauth-${index}-redirect`;
  const scopeId = `mcp-oauth-${index}-scope`;

  return (
    <details
      open={open}
      onToggle={(event) => setOpen(event.currentTarget.open)}
      className="group mt-3 overflow-hidden rounded-md border border-border"
    >
      <summary className="flex cursor-pointer list-none items-center gap-2 bg-raised px-3 py-1.5 text-xs font-medium text-muted select-none hover:text-text [&::-webkit-details-marker]:hidden">
        <ChevronRightIcon
          className={`h-3 w-3 shrink-0 text-muted transition-transform group-hover:text-text ${open ? 'rotate-90' : ''}`}
        />
        {t('mcpOauthClient')}
      </summary>
      <div className="px-3 py-3">
        <p className="m-0 mb-3 text-xs text-muted">{t('mcpOauthClientHint')}</p>
        <div className="grid grid-cols-[140px_1fr] items-center gap-x-4 gap-y-3">
          <label htmlFor={clientIdId} className="text-xs font-medium text-muted">
            {t('mcpOauthClientId')}
          </label>
          <TextInput
            id={clientIdId}
            value={oauth?.clientId ?? ''}
            onChange={(event) => set({ clientId: event.target.value || null })}
            className="w-full font-mono"
          />

          <label htmlFor={redirectId} className="text-xs font-medium text-muted">
            {t('mcpOauthRedirect')}
          </label>
          <div>
            <TextInput
              id={redirectId}
              value={oauth?.redirectUri ?? ''}
              onChange={(event) => set({ redirectUri: event.target.value || null })}
              placeholder="http://localhost:9000/callback"
              className="w-full font-mono"
            />
            <p className="m-0 mt-1 text-xs text-faint">{t('mcpOauthRedirectHint')}</p>
          </div>

          <label htmlFor={scopeId} className="text-xs font-medium text-muted">
            {t('mcpOauthScope')}
          </label>
          <div>
            <TextInput
              id={scopeId}
              value={oauth?.scope ?? ''}
              onChange={(event) => set({ scope: event.target.value || null })}
              className="w-full font-mono"
            />
            <p className="m-0 mt-1 text-xs text-faint">{t('mcpOauthScopeHint')}</p>
          </div>
        </div>
      </div>
    </details>
  );
}
