export type ConversationStatus =
  | 'todo' | 'needs-input' | 'in-progress' | 'in-review'
  | 'done' | 'cancelled' | 'archived';

export type ConversationCategory =
  | 'user-story' | 'bug' | 'feature' | 'improvement' | 'task';

export interface Agent {
  id: string;
  name: string;
  avatar: string;
  isActive: boolean;
}

export interface SidechainStep {
  status: 'running' | 'completed' | 'failed' | 'idle';
  toolName?: string;
}

export interface LastActivity {
  toolName: string;
  summary?: string;
  outputHint?: string;
  status: 'running' | 'completed' | 'failed';
}

export interface Conversation {
  id: string;
  title: string;
  description: string;
  category: ConversationCategory;
  status: ConversationStatus;
  previousStatus?: ConversationStatus;
  lastMessage: string;
  agents: Agent[];
  gitBranch?: string;
  hasError: boolean;
  errorMessage?: string;
  isInterrupted: boolean;
  hasQuestion: boolean;
  isRateLimited: boolean;
  rateLimitResetDisplay?: string;
  rateLimitResetTime?: string;
  sidechainSteps?: SidechainStep[];
  lastActivity?: LastActivity;
  lastStatusText?: string;
  createdAt: string;
  updatedAt: string;
  filePath?: string;
  workspacePath?: string;
  worktreeName?: string;
  provider: string;
}

export interface ProjectManifest {
  encodedPath: string;
  decodedPath?: string;
  name: string;
  fileCount: number;
  enabled: boolean;
  autoExcluded: boolean;
  excludeReason?: string;
}

export interface IndexingProgress {
  phase: 'discovery' | 'scanning' | 'complete';
  totalProjects: number;
  scannedProjects: number;
  totalFiles: number;
  scannedFiles: number;
  currentProject?: string;
}

export interface Config {
  claudeCodePath: string;
  showTaskDescription: boolean;
  showTaskLatest: boolean;
  showTaskGitBranch: boolean;
  enableSummarization: boolean;
  imageGenerationApi: string;
  autoRestartAfterRateLimit: boolean;
  theme: string;
}

export const DEFAULT_CONFIG: Config = {
  claudeCodePath: '~/.claude',
  showTaskDescription: true,
  showTaskLatest: true,
  showTaskGitBranch: true,
  enableSummarization: false,
  imageGenerationApi: 'none',
  autoRestartAfterRateLimit: false,
  theme: 'auto',
};
