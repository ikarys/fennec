// Tests the undo affordance rendered by the ToolCard component.
import { describe, it, expect } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { ToolCard } from './ToolCard';
import { DisplayPrefsProvider } from '../../lib/display';
import { CanvasSessionContext } from '../canvas/CanvasContext';
import type { DisplayPrefs } from '../../lib/api';
import type { ToolCallView } from '../../lib/threadView';

function prefs(toolResultsOpen: boolean, reasoningOpen: boolean): DisplayPrefs {
  return { reasoningOpen, toolResultsOpen, fontSize: 14, language: 'en', sounds: true };
}

function render(tool: ToolCallView, toolResultsOpen = true): string {
  return renderToStaticMarkup(
    <CanvasSessionContext.Provider value="s1">
      <DisplayPrefsProvider value={prefs(toolResultsOpen, false)}>
        <ToolCard tool={tool} />
      </DisplayPrefsProvider>
    </CanvasSessionContext.Provider>
  );
}

function renderNoSession(tool: ToolCallView): string {
  return renderToStaticMarkup(
    <DisplayPrefsProvider value={prefs(true, false)}>
      <ToolCard tool={tool} />
    </DisplayPrefsProvider>
  );
}

const baseTool: ToolCallView = {
  id: 't1',
  name: 'write_file',
  args: { path: 'a.txt' },
  status: 'success',
  stdout: '',
  stderr: '',
  output: 'ok',
};

describe('ToolCard undo', () => {
  it('undo button appears on an available snapshot and warns that later changes are lost', () => {
    const markup = render({ ...baseTool, undo: 'available' });
    expect(markup).toContain('title="Undo this change: the file goes back');
    expect(markup).toContain('Any later change to this file is lost.');
  });

  it('too large shows cannot be undone', () => {
    const markup = render({ ...baseTool, undo: 'tooLarge' });
    expect(markup).toContain('cannot be undone');
    expect(markup).not.toContain('Undo this change:');
  });

  it('an undone call shows undone and no button', () => {
    const markup = render({ ...baseTool, undo: 'available', undone: true });
    expect(markup).toContain('verified · undone');
    expect(markup).not.toContain('Undo this change:');
  });

  it('no session, no undo button', () => {
    const markup = renderNoSession({ ...baseTool, undo: 'available' });
    expect(markup).not.toContain('Undo this change:');
  });
});
