// Host approvals say what the model wants to run and why, and offer only the
// answers the server allows; a finished host call is marked as verified.
import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import type { PendingApproval } from '../../lib/api/sessions';
import { ApprovalDecision } from './ApprovalDecision';
import { rowKeyAction } from './DecisionBar';
import { DisplayPrefsProvider } from '../../lib/display';
import { ToolCard } from './ToolCard';
import type { ToolCallView } from '../../lib/threadView';

function host(overrides: Partial<PendingApproval> = {}): PendingApproval {
  return {
    callId: 'c1',
    subject: 'git push',
    kind: 'host',
    pattern: 'git push',
    access: null,
    folders: [],
    reason: 'needs the network',
    onceOnly: false,
    irreversible: null,
    ...overrides
  };
}

function renderApproval(approval: PendingApproval): string {
  return renderToStaticMarkup(
    <ApprovalDecision approval={approval} onAnswer={() => {}} disabled={false} open={true} onToggle={() => {}} />
  );
}

function renderToolCard(tool: ToolCallView): string {
  return renderToStaticMarkup(
    <DisplayPrefsProvider value={{ reasoningOpen: false, toolResultsOpen: false, fontSize: 14, language: 'en', sounds: true }}>
      <ToolCard tool={tool} />
    </DisplayPrefsProvider>
  );
}

describe('ApprovalDecision', () => {
  it('host approval shows the command, the reason and the outside-the-sandbox warning', () => {
    const html = renderApproval(host());
    expect(html).toContain('git push');
    expect(html).toContain('needs the network');
    expect(html).toContain('outside the sandbox, with your rights');
    expect(renderApproval(host({ reason: null }))).toContain('no reason given');
  });

  it('once-only host approval offers only once and never', () => {
    const onceOnly = renderApproval(host({ onceOnly: true }));
    expect(onceOnly).toContain('aria-label="Never"');
    expect(onceOnly).toContain('Run once');
    expect(onceOnly).not.toContain('aria-label="Session"');
    expect(onceOnly).not.toContain('aria-label="Always"');
    const full = renderApproval(host());
    expect(full).toContain('aria-label="Never"');
    expect(full).toContain('aria-label="Always"');
    expect(full).toContain('aria-label="Session"');
    expect(full).toContain('Run once');
  });

  it('an irreversible act is marked and offers only once and never', () => {
    const html = renderApproval(
      host({ subject: 'terraform apply tfplan', onceOnly: true, irreversible: 'terraform apply' })
    );
    expect(html).toContain('irreversible act');
    expect(html).toContain('Irreversible act on a shared system (terraform apply)');
    expect(html).toContain('Run once');
    expect(html).toContain('aria-label="Never"');
    expect(html).not.toContain('aria-label="Session"');
    expect(html).not.toContain('aria-label="Always"');
    expect(renderApproval(host())).not.toContain('Irreversible act');
  });

  it('Enter answers once', () => {
    expect(rowKeyAction('Enter', true)).toBe('default');
    expect(rowKeyAction('Enter', false)).toBe('toggle');
    expect(rowKeyAction(' ', true)).toBe('toggle');
    expect(rowKeyAction('a', true)).toBeNull();
  });
});

describe('ToolCard', () => {
  it('ToolCard marks a host result as run outside the sandbox, approved by the human', () => {
    const tool: ToolCallView = {
      id: 't',
      name: 'run_command',
      args: { command: 'git push' },
      status: 'success',
      stdout: '',
      stderr: '',
      output: 'ok',
      exitCode: 0,
      onHost: true
    };
    expect(renderToolCard(tool)).toContain('verified · outside the sandbox');
    expect(renderToolCard({ ...tool, onHost: undefined })).not.toContain('verified · outside the sandbox');
  });
});
