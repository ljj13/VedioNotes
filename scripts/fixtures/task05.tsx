import React from 'react';
import { createRoot } from 'react-dom/client';
import HomeWorkspace from '../../src/components/HomeWorkspace';
import LibraryWorkspace from '../../src/components/LibraryWorkspace';
import QaWorkspace from '../../src/components/QaWorkspace';
import TaskHistoryWorkspace from '../../src/components/TaskHistoryWorkspace';
import WorkbenchShell from '../../src/components/WorkbenchShell';
import type { WorkbenchNavigationState, WorkbenchView } from '../../src/lib/workbenchNavigation';
import '../../src/styles/app.css';
import '../../src/styles/concept-workbench.css';

const params = new URLSearchParams(window.location.search);
const requested = params.get('view');
const view: WorkbenchView = requested === 'home' || requested === 'qa' || requested === 'tasks' ? requested : 'library';
document.documentElement.dataset.theme = params.get('theme') === 'dark' ? 'dark' : 'light';

const navigation: WorkbenchNavigationState = {
  view,
  settingsSection: 'transcription',
  returnView: 'create',
  sidebarCollapsed: false,
};

function Fixture() {
  const content = view === 'home'
    ? <HomeWorkspace noteCount={0} readyLocalModelCount={0} recentNotes={[]} serviceReady serviceDetail="Whisper · CUDA 就绪" onCreate={() => {}} onOpenLibrary={() => {}} onOpenTasks={() => {}} />
    : view === 'qa'
      ? <QaWorkspace />
      : view === 'tasks'
        ? <TaskHistoryWorkspace onRetry={() => {}} onOpenNote={() => {}} onOpenLog={() => {}} />
        : <LibraryWorkspace initialSelectedId={7} />;

  return <WorkbenchShell
    navigation={navigation}
    onNavigate={() => {}}
    onToggleSidebar={() => {}}
    serviceStatus={{ ready: true, detail: 'Whisper · CUDA 就绪' }}
    theme={document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light'}
  >{content}</WorkbenchShell>;
}

createRoot(document.getElementById('root')!).render(<Fixture />);
