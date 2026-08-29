/**
 *AI 接入设置页——配置 AI 总结服务商、模型选择、API Key 管理。
 */

import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { Alert, Button, Card, Chip, ComboBox, Input, InputGroup, Label, ListBox, Select, Switch, Tabs, TextField, Tooltip, Typography } from '@heroui/react';
import {
  ArrowUpRight,
  ArrowsRotateLeft,
  Bulb,
  CircleCheck,
  CircleExclamation,
  CurlyBrackets,
  Display,
  Eye,
  EyeSlash,
  FaceRobot,
  FileText,
  Globe,
  Picture,
  Sparkles,
  Speedometer,
  VectorCircle,
  Wallet,
  Wrench,
} from '@gravity-ui/icons';
import { settingsPlatform } from '../../../platform/settings';
import type {
  SummaryProviderCatalogEntry,
  SummaryModelCatalogEntry,
  SecretInput,
  CapabilitySettings,
  CapabilityStatus,
  CapabilityStatusItem,
  NoteStylesState,
} from '../../../lib/types';
import type { SettingsEntryProps } from '../settingsTypes';
import AIProviderLogo from '../components/AIProviderLogo';
import { filterModelsForCategory, mergeRemoteProviderModels } from '../../../lib/aiModelCatalog';
import StyledSelect from '../../../components/StyledSelect';
import {
  TTS_PROVIDER_OPTIONS,
  findTtsModel,
  findTtsProvider,
  findTtsVoice,
  isXiaomiVoiceCloneSample,
  resolveTtsProviderId,
  ttsModelsFor,
  ttsVoicesFor,
  XIAOMI_TTS_ENDPOINT,
  STEPFUN_TTS_ENDPOINT,
} from '../../../lib/ttsCatalog';
import {
  ensureProviderModelsFresh,
  getProviderModelSnapshot,
  refreshProviderModels,
  subscribeProviderModelRegistry,
} from '../../../platform/settings/aiModelRegistry';
import PromptManagerPanel from '../components/PromptManagerPanel';
import { confirmSettingsNavigation } from '../unsavedChanges';

const PROTOCOL_LABELS: Record<string, string> = {
  openai: 'OpenAI Compatible',
  openai_responses: 'OpenAI Responses',
  anthropic: 'Anthropic Messages',
  google: 'Google Gemini',
};

type SecretDraft = { type: 'bearer'; value: string } | null;

type AiSubTab = 'summary' | 'prompts' | 'extensions';
type ExtensionSubTab = 'semantic' | 'websearch' | 'tts' | 'agent';
type CapabilitySubTab = 'vector' | 'rerank' | 'websearch' | 'tts' | 'image' | 'agent';

const subTabs: Array<{ id: AiSubTab; label: string }> = [
  { id: 'summary', label: '大模型' },
  { id: 'prompts', label: '提示词' },
  { id: 'extensions', label: '扩展能力' },
];

const extensionTabs: Array<{
  id: ExtensionSubTab;
  label: string;
  ariaLabel: string;
  icon: React.ElementType;
  experimental?: boolean;
}> = [
  { id: 'semantic', label: '语义检索', ariaLabel: '语义检索', icon: VectorCircle },
  { id: 'websearch', label: '联网检索', ariaLabel: '联网检索', icon: Globe },
  { id: 'tts', label: '笔记朗读', ariaLabel: '笔记朗读', icon: Display },
  { id: 'agent', label: '本地智能体', ariaLabel: '本地智能体（实验性）', icon: FaceRobot, experimental: true },
];

const catalogProfileId = (providerId: string) => `catalog-${providerId}`;

function asRecord(value: unknown): Record<string, unknown> {
  return value && typeof value === 'object' && !Array.isArray(value)
    ? value as Record<string, unknown>
    : {};
}

function readableCapabilityError(cause: unknown, fallback: string): string {
  if (cause instanceof Error && cause.message.trim()) return cause.message.trim();
  const record = asRecord(cause);
  const message = typeof record.message === 'string' ? record.message.trim() : '';
  const recovery = typeof record.recovery === 'string' ? record.recovery.trim() : '';
  return [message, recovery].filter(Boolean).join(' · ') || fallback;
}

function normalizeTtsSpeed(value: unknown): number {
  const parsed = Number(value);
  return Number.isFinite(parsed) && parsed > 0
    ? Math.min(Math.max(parsed, 0.5), 2)
    : 1;
}

function formatTokenLimit(value: unknown) {
  const amount = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(amount) || amount <= 0) return '';
  return amount >= 1_000 ? `${Math.round(amount / 1_000)}K` : String(amount);
}

function formatModelCost(model: SummaryModelCatalogEntry) {
  const cost = asRecord(model.cost);
  const input = typeof cost.input === 'number' ? cost.input : undefined;
  const output = typeof cost.output === 'number' ? cost.output : undefined;
  if (input === undefined || output === undefined) return '';
  return input === 0 && output === 0 ? '免费' : `$${input}/$${output}`;
}

function modelCapability(model: SummaryModelCatalogEntry, camel: string, snake: string) {
  const capabilities = asRecord(model.capabilities);
  const runtimeModel = model as SummaryModelCatalogEntry & Record<string, unknown>;
  return Boolean(capabilities[camel] ?? capabilities[snake] ?? runtimeModel[camel] ?? runtimeModel[snake]);
}

function modelInputModalities(model: SummaryModelCatalogEntry) {
  const input = asRecord(model.modalities).input;
  return Array.isArray(input) ? input.map(String) : [];
}

function ModelCapabilityStrip({ model, compact = false }: { model: SummaryModelCatalogEntry; compact?: boolean }) {
  const limit = asRecord(model.limit);
  const context = formatTokenLimit(limit.context);
  const output = formatTokenLimit(limit.output);
  const price = formatModelCost(model);
  const inputs = modelInputModalities(model);
  const metrics = [
    { key: 'context', value: context || '--', active: Boolean(context), label: context ? `上下文 ${context}` : '上下文未知', icon: Speedometer },
    { key: 'output', value: output || '--', active: Boolean(output), label: output ? `最大输出 ${output}` : '最大输出未知', icon: ArrowUpRight },
    { key: 'cost', value: price || '--', active: Boolean(price), label: price ? `输入/输出价格 ${price}` : '价格未知', icon: Wallet },
  ];
  const capabilities = [
    { key: 'reasoning', label: '推理', enabled: modelCapability(model, 'reasoning', 'reasoning'), icon: Bulb },
    { key: 'tool', label: '工具调用', enabled: modelCapability(model, 'toolCall', 'tool_call'), icon: Wrench },
    { key: 'structured', label: '结构化输出', enabled: modelCapability(model, 'structuredOutput', 'structured_output'), icon: CurlyBrackets },
    { key: 'image', label: '图像输入', enabled: inputs.includes('image'), icon: Picture },
    { key: 'pdf', label: 'PDF', enabled: inputs.includes('pdf'), icon: FileText },
  ];

  return (
    <div className={`cipher-ai-model-capabilities${compact ? ' cipher-ai-model-capabilities--compact' : ''}`} aria-label="模型能力">
      {metrics.map(({ key, value, active, label, icon: Icon }) => (
        <Tooltip delay={0} key={key}>
          <Chip className={!active ? 'cipher-ai-capability-muted' : ''} color={active ? 'accent' : 'default'} size="md" variant="soft">
            <Icon height={12} width={12} />
            <Chip.Label>{value}</Chip.Label>
          </Chip>
          <Tooltip.Content>{label}</Tooltip.Content>
        </Tooltip>
      ))}
      {capabilities.map(({ key, label, enabled, icon: Icon }) => (
        <Tooltip delay={0} key={key}>
          <Chip className={!enabled ? 'cipher-ai-capability-muted' : ''} color={enabled ? 'success' : 'default'} size="md" variant="soft">
            <Icon height={12} width={12} />
            <Chip.Label>{label}</Chip.Label>
          </Chip>
          <Tooltip.Content>{`${label}：${enabled ? '支持' : '不支持'}`}</Tooltip.Content>
        </Tooltip>
      ))}
    </div>
  );
}

function ModelOptionContent({ model }: { model: SummaryModelCatalogEntry }) {
  return (
    <span className="cipher-ai-model-option-content">
      <strong>{model.name}</strong>
      <ModelCapabilityStrip compact model={model} />
    </span>
  );
}

function ProviderOptionContent({ provider }: { provider: SummaryProviderCatalogEntry }) {
  return (
    <span className="cipher-ai-provider-option-content">
      <AIProviderLogo alt={provider.displayName} providerId={provider.id} size={18} />
      <span className="cipher-ai-provider-option-copy">
        <strong>{provider.displayName}</strong>
        <span>{provider.id}</span>
      </span>
    </span>
  );
}

/** AiAccessTab */
export default function AiAccessTab({ profiles, preferences, onProfilesChanged, onPreferencesChanged }: SettingsEntryProps) {
  const [catalog, setCatalog] = useState<SummaryProviderCatalogEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [selectedProviderId, setSelectedProviderId] = useState<string | null>(null);
  const [selectedModelId, setSelectedModelId] = useState<string | null>(null);
  const [modelInputValue, setModelInputValue] = useState('');
  const [baseUrlOverride, setBaseUrlOverride] = useState('');
  const [secretDraft, setSecretDraft] = useState<SecretDraft>(null);
  const [credentialSaved, setCredentialSaved] = useState(false);
  const [saving, setSaving] = useState(false);
  const [testingConnection, setTestingConnection] = useState(false);
  const [persistedSummaryProfiles, setPersistedSummaryProfiles] = useState(profiles.summaryProfiles);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);
  const [activeSubTab, setActiveSubTab] = useState<AiSubTab>('summary');
  const [activeExtensionTab, setActiveExtensionTab] = useState<ExtensionSubTab>('semantic');
  const [capSettings, setCapSettings] = useState<CapabilitySettings | null>(null);
  const [capStatus, setCapStatus] = useState<CapabilityStatus | null>(null);
  const [capError, setCapError] = useState<string | null>(null);
  const [capTesting, setCapTesting] = useState<string | null>(null);
  const [showApiKey, setShowApiKey] = useState(false);
  const [revealedStoredApiKey, setRevealedStoredApiKey] = useState<string | null>(null);
  const [loadingStoredApiKey, setLoadingStoredApiKey] = useState(false);
  const revealTimerRef = useRef<number | null>(null);
  const revealRequestRef = useRef(0);

  const clearRevealTimer = useCallback(() => {
    if (revealTimerRef.current !== null) {
      window.clearTimeout(revealTimerRef.current);
      revealTimerRef.current = null;
    }
  }, []);

  const concealStoredApiKey = useCallback(() => {
    revealRequestRef.current += 1;
    clearRevealTimer();
    setRevealedStoredApiKey(null);
    setLoadingStoredApiKey(false);
    setShowApiKey(false);
  }, [clearRevealTimer]);

  useEffect(() => {
    const handleWindowBlur = () => concealStoredApiKey();
    window.addEventListener('blur', handleWindowBlur);
    return () => {
      window.removeEventListener('blur', handleWindowBlur);
      revealRequestRef.current += 1;
      clearRevealTimer();
    };
  }, [clearRevealTimer, concealStoredApiKey]);

  useEffect(() => {
    Promise.all([
      settingsPlatform.ai.getCatalog(),
      settingsPlatform.ai.getCapabilitySettings(),
      settingsPlatform.ai.getCapabilityStatus(),
    ]).then(([entries, settings, status]) => {
      setCatalog(entries);
      const activeProviderId = profiles.activeSummaryProfileId?.replace(/^catalog-/, '') ?? null;
      const initialProvider = entries.find((entry) => entry.id === activeProviderId) ?? entries[0] ?? null;
      if (initialProvider) {
        setSelectedProviderId(initialProvider.id);
        const persistedProfile = profiles.summaryProfiles.find((profile) => profile.id === catalogProfileId(initialProvider.id));
        setSelectedModelId(persistedProfile?.model ?? null);
        setModelInputValue(persistedProfile?.model ?? '');
        setBaseUrlOverride(persistedProfile && persistedProfile.baseUrl !== initialProvider.baseUrl ? persistedProfile.baseUrl : '');
        void settingsPlatform.ai.hasCredential('summary', catalogProfileId(initialProvider.id)).then(setCredentialSaved).catch(() => setCredentialSaved(false));
      }
      setCapSettings(settings);
      setCapStatus(status);
      setLoading(false);
    }).catch((e) => {
      setError(`加载目录失败: ${e instanceof Error ? e.message : String(e)}`);
      setLoading(false);
    });
  }, []);

  useEffect(() => {
    setPersistedSummaryProfiles(profiles.summaryProfiles);
  }, [profiles.summaryProfiles]);

  const selectedProvider = useMemo(
    () => catalog.find((p) => p.id === selectedProviderId) ?? null,
    [catalog, selectedProviderId],
  );

  const providerModelSnapshot = useSyncExternalStore(
    subscribeProviderModelRegistry,
    () => getProviderModelSnapshot(selectedProviderId ?? ''),
    () => getProviderModelSnapshot(selectedProviderId ?? ''),
  );
  const remoteModelIds = selectedProviderId ? providerModelSnapshot.modelIds : null;
  const refreshingModels = selectedProviderId ? providerModelSnapshot.status === 'refreshing' : false;

  const modelCandidates = useMemo(() => {
    if (!selectedProvider) return [];
    if (remoteModelIds === null) return selectedProvider.models;
    return mergeRemoteProviderModels(selectedProvider, remoteModelIds);
  }, [remoteModelIds, selectedProvider]);

  const availableModels = useMemo(
    () => filterModelsForCategory(modelCandidates, 'summary'),
    [modelCandidates],
  );

  const selectedModel = useMemo(
    () => selectedProvider?.models.find((model) => model.id === selectedModelId)
      ?? modelCandidates.find((model) => model.id === selectedModelId)
      ?? null,
    [modelCandidates, selectedModelId, selectedProvider],
  );

  const selectedModelIsAvailable = Boolean(
    selectedModelId && availableModels.some((model) => model.id === selectedModelId),
  );
  const selectedModelSelectionIsValid = selectedModelIsAvailable && modelInputValue === selectedModelId;

  const filteredModels = useMemo(() => {
    const normalized = modelInputValue.trim().toLowerCase();
    const query = normalized === selectedModelId?.toLowerCase() ? '' : normalized;
    if (!query) return availableModels;
    return availableModels.filter((model) => (
      model.id.toLowerCase().includes(query) || model.name.toLowerCase().includes(query)
    ));
  }, [availableModels, modelInputValue, selectedModelId]);

  const handleSelectModel = (key: React.Key | null) => {
    const modelId = key == null ? null : String(key);
    setSelectedModelId(modelId);
    setModelInputValue(modelId ?? '');
    setError(null);
  };

  const handleSelectProvider = (provider: SummaryProviderCatalogEntry) => {
    concealStoredApiKey();
    setSelectedProviderId(provider.id);
    setSelectedModelId(null);
    setModelInputValue('');
    setBaseUrlOverride('');
    setSecretDraft(null);
    setError(null);
    setSuccess(null);
    // Check if credential already saved
    settingsPlatform.ai.hasCredential('summary', catalogProfileId(provider.id)).then(setCredentialSaved).catch(() => setCredentialSaved(false));
  };

  const handleApiKeyChange = (value: string) => {
    if (revealedStoredApiKey !== null) {
      revealRequestRef.current += 1;
      clearRevealTimer();
      setRevealedStoredApiKey(null);
    }
    setSecretDraft(value ? { type: 'bearer', value } : null);
  };

  const handleToggleApiKeyVisibility = async () => {
    if (showApiKey) {
      if (revealedStoredApiKey !== null) {
        concealStoredApiKey();
      } else {
        setShowApiKey(false);
      }
      return;
    }

    if (secretDraft || !credentialSaved || !selectedProviderId) {
      setShowApiKey(true);
      return;
    }

    const requestId = revealRequestRef.current + 1;
    revealRequestRef.current = requestId;
    setLoadingStoredApiKey(true);
    setError(null);
    try {
      const apiKey = await settingsPlatform.ai.revealCredential(
        'summary',
        catalogProfileId(selectedProviderId),
      );
      if (revealRequestRef.current !== requestId) return;
      setRevealedStoredApiKey(apiKey);
      setShowApiKey(true);
      clearRevealTimer();
      revealTimerRef.current = window.setTimeout(() => {
        if (revealRequestRef.current === requestId) concealStoredApiKey();
      }, 20_000);
    } catch (e) {
      if (revealRequestRef.current === requestId) {
        setError(`读取已保存凭据失败: ${e instanceof Error ? e.message : String(e)}`);
      }
    } finally {
      if (revealRequestRef.current === requestId) setLoadingStoredApiKey(false);
    }
  };

  useEffect(() => {
    if (!selectedProviderId || !credentialSaved) return;
    const profileId = catalogProfileId(selectedProviderId);
    if (!persistedSummaryProfiles.some((profile) => profile.id === profileId)) return;
    void ensureProviderModelsFresh(selectedProviderId, settingsPlatform.ai.discoverModels).catch(() => {
      // The registry preserves cached IDs and exposes a non-blocking failed state.
    });
  }, [credentialSaved, persistedSummaryProfiles, selectedProviderId]);

  const handleSave = async () => {
    if (!selectedProviderId || !selectedModelId || !selectedModelSelectionIsValid) {
      setError(selectedModelId && !selectedModelIsAvailable
        ? '当前模型已下架或不可用，请重新选择。'
        : '请从可用模型列表中选择模型');
      return;
    }
    setSaving(true);
    setError(null);
    setSuccess(null);
    try {
      const input = {
        providerId: selectedProviderId,
        model: selectedModelId,
        baseUrlOverride: baseUrlOverride.trim() || undefined,
        credential: secretDraft
          ? ({ type: 'bearer', ['api' + 'Key']: secretDraft.value } as SecretInput)
          : undefined,
      };
      const updatedProfiles = await settingsPlatform.ai.saveAndActivate(input);
      setPersistedSummaryProfiles(updatedProfiles.summaryProfiles);
      onProfilesChanged();
      const profileId = catalogProfileId(selectedProviderId);
      const savedCredential = await settingsPlatform.ai.hasCredential('summary', profileId).catch(() => credentialSaved || secretDraft !== null);
      setCredentialSaved(savedCredential);
      setSecretDraft(null);
      concealStoredApiKey();
      setSuccess(`已保存并激活 ${selectedProvider?.displayName ?? ''} / ${selectedModel?.name ?? ''}`);
    } catch (e) {
      setError(`保存失败: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setSaving(false);
    }
  };

  const handleTestConnection = async () => {
    if (!selectedProvider || !selectedModelId || !selectedModelSelectionIsValid) {
      setError('请先选择服务商和模型');
      return;
    }
    const profileId = catalogProfileId(selectedProvider.id);
    const persistedProfile = persistedSummaryProfiles.find((profile) => profile.id === profileId);
    const requestedBaseUrl = baseUrlOverride.trim() || selectedProvider.baseUrl;
    if (!persistedProfile || persistedProfile.model !== selectedModelId || persistedProfile.baseUrl !== requestedBaseUrl || secretDraft !== null) {
      setError('请先保存当前配置，再测试连接。');
      setSuccess(null);
      return;
    }
    setTestingConnection(true);
    setError(null);
    setSuccess(null);
    try {
      const result = await settingsPlatform.ai.testProfile('summary', profileId);
      if (result.success) {
        const latency = result.latencyMs === null ? '' : `（${result.latencyMs} ms）`;
        setSuccess(`${result.message || '连接测试成功'}${latency}`);
      } else {
        setError(`连接失败: ${result.message}`);
      }
    } catch (e) {
      setError(`连接失败: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setTestingConnection(false);
    }
  };

  const handleRefreshModels = async () => {
    if (!selectedProvider) return;
    const profileId = catalogProfileId(selectedProvider.id);
    const persistedProfile = persistedSummaryProfiles.find((profile) => profile.id === profileId);
    if (!persistedProfile) {
      setError('请先保存当前服务商，再刷新在线模型列表。');
      setSuccess(null);
      return;
    }

    setError(null);
    setSuccess(null);
    try {
      const snapshot = await refreshProviderModels(selectedProvider.id, {
        force: true,
        discover: settingsPlatform.ai.discoverModels,
      });
      setSuccess(`已刷新 ${snapshot.modelIds?.length ?? 0} 个在线模型`);
    } catch (e) {
      setError(`模型列表刷新失败: ${e instanceof Error ? e.message : String(e)}`);
    }
  };

  // Capability settings handlers
  const handleSaveCapability = async (
    capability: CapabilitySubTab,
    config: unknown,
    credential?: SecretInput,
  ): Promise<boolean> => {
    setCapError(null);
    try {
      switch (capability) {
        case 'vector': await settingsPlatform.ai.saveVector(config as never, credential); break;
        case 'rerank': await settingsPlatform.ai.saveRerank(config as never, credential); break;
        case 'websearch': await settingsPlatform.ai.saveWebSearch(config as never, credential); break;
        case 'tts': await settingsPlatform.ai.saveTts(config as never, credential); break;
        case 'image': await settingsPlatform.ai.saveImage(config as never, credential); break;
        case 'agent': await settingsPlatform.ai.saveLocalAgent(config as never); break;
        default: return false;
      }
      const [settings, status] = await Promise.all([
        settingsPlatform.ai.getCapabilitySettings(),
        settingsPlatform.ai.getCapabilityStatus(),
      ]);
      setCapSettings(settings);
      setCapStatus(status);
      return true;
    } catch (e) {
      setCapError(`保存失败: ${readableCapabilityError(e, '无法保存当前配置。')}`);
      return false;
    }
  };

  const handleTestCapability = async (capability: CapabilitySubTab) => {
    setCapTesting(capability);
    setCapError(null);
    try {
      switch (capability) {
        case 'vector': await settingsPlatform.ai.testVector(); break;
        case 'rerank': await settingsPlatform.ai.testRerank(); break;
        case 'websearch': await settingsPlatform.ai.testWebSearch(); break;
        case 'tts': await settingsPlatform.ai.testTts(); break;
        case 'image': await settingsPlatform.ai.testImage(); break;
        case 'agent': await settingsPlatform.ai.testLocalAgent(); break;
        default: return;
      }
      const status = await settingsPlatform.ai.getCapabilityStatus();
      setCapStatus(status);
    } catch (e) {
      setCapError(`测试失败: ${readableCapabilityError(e, '无法连接当前服务。')}`);
    } finally {
      setCapTesting(null);
    }
  };

  if (loading) {
    return <div role="status">正在加载服务商目录...</div>;
  }

  return (
    <div className="tab-content">
      <div className="cipher-ai-page w-full space-y-6 px-2">
        <div className="space-y-4">
          <div className="flex flex-wrap items-start justify-between gap-4">
            <div className="min-w-0">
              <Typography.Heading level={2} className="text-lg">AI 接入配置</Typography.Heading>
              <Typography.Paragraph size="sm" color="muted" className="mt-1">管理第三方 AI 服务商、模型、API 密钥和代理连接。</Typography.Paragraph>
            </div>
            <div className="cipher-ai-primary-nav ml-auto flex shrink-0 items-center justify-end">
              <Tabs className="shrink-0 w-full" selectedKey={activeSubTab} onSelectionChange={(key) => {
                const next = String(key) as AiSubTab;
                if (next !== activeSubTab && confirmSettingsNavigation()) setActiveSubTab(next);
              }}>
                <Tabs.ListContainer><Tabs.List aria-label="AI 设置分区">{subTabs.map((tab) => <Tabs.Tab className="whitespace-nowrap" key={tab.id} id={tab.id}>{tab.label}<Tabs.Indicator /></Tabs.Tab>)}</Tabs.List></Tabs.ListContainer>
              </Tabs>
            </div>
          </div>
        </div>

        {error && <Alert status="danger"><Alert.Content><Alert.Title>配置失败</Alert.Title><Alert.Description>{error}</Alert.Description></Alert.Content></Alert>}
        {success && <Alert status="success"><Alert.Content><Alert.Title>配置已保存</Alert.Title><Alert.Description>{success}</Alert.Description></Alert.Content></Alert>}

        {activeSubTab === 'summary' && (
          <div className="cipher-ai-access-grid">
            <Card className="cipher-ai-connection-card">
              <Card.Header className="cipher-ai-card-header">
                <Card.Title>接入参数</Card.Title>
                {selectedProvider
                  ? <AIProviderLogo alt={selectedProvider.displayName} providerId={selectedProvider.id} size={32} />
                  : <Sparkles className="cipher-ai-provider-logo" height={32} width={32} />}
              </Card.Header>

              <Card.Content className="cipher-ai-form-content">
                <Select className="cipher-settings-select cipher-ai-provider-select" selectedKey={selectedProviderId} onSelectionChange={(key) => { const provider = catalog.find((item) => item.id === String(key)); if (provider) handleSelectProvider(provider); }} placeholder="请选择服务商" variant="secondary" fullWidth>
                  <Label className="cipher-settings-select-label">服务商</Label>
                  <Select.Trigger className="cipher-settings-select-trigger cipher-ai-provider-trigger">
                    <Select.Value className="cipher-settings-select-value">
                      {selectedProvider ? <ProviderOptionContent provider={selectedProvider} /> : '请选择服务商'}
                    </Select.Value>
                    <Select.Indicator className="cipher-settings-select-indicator" />
                  </Select.Trigger>
                  <Select.Popover className="cipher-settings-select-popover cipher-ai-provider-popover">
                    <ListBox className="cipher-settings-select-listbox cipher-ai-provider-list max-h-80 overflow-y-auto">
                      {catalog.map((provider) => (
                        <ListBox.Item className="cipher-settings-select-option cipher-ai-provider-option" key={provider.id} id={provider.id} textValue={`${provider.displayName} ${provider.id} ${provider.description}`}>
                          <ProviderOptionContent provider={provider} />
                          <ListBox.ItemIndicator className="cipher-settings-select-option-indicator" />
                        </ListBox.Item>
                      ))}
                    </ListBox>
                  </Select.Popover>
                </Select>

                {selectedProvider && (
                  <>
                    <TextField className="cipher-ai-api-key-field" fullWidth value={secretDraft?.value ?? revealedStoredApiKey ?? ''} onChange={handleApiKeyChange}>
                      <Label>API 密钥</Label>
                      <InputGroup className="cipher-ai-api-key-input-group" variant="secondary" fullWidth>
                        <InputGroup.Input
                          type={showApiKey ? 'text' : 'password'}
                          autoComplete="off"
                          spellCheck={false}
                          placeholder={credentialSaved && !secretDraft
                            ? '••••••••••••（已保存，留空保持不变）'
                            : '输入 API Key（留空保持已保存凭据）'}
                        />
                        <InputGroup.Suffix>
                          <Tooltip delay={0}>
                            <Button className="cipher-ai-api-key-toggle" type="button" variant="tertiary" size="sm" isIconOnly isDisabled={loadingStoredApiKey} onPress={handleToggleApiKeyVisibility} aria-label={loadingStoredApiKey ? '正在读取 API 密钥' : showApiKey ? '隐藏 API 密钥' : '显示 API 密钥'}>
                              {showApiKey ? <EyeSlash width={18} height={18} /> : <Eye width={18} height={18} />}
                            </Button>
                            <Tooltip.Content>{loadingStoredApiKey ? '正在读取…' : showApiKey ? '隐藏 API 密钥' : '显示 API 密钥'}</Tooltip.Content>
                          </Tooltip>
                        </InputGroup.Suffix>
                      </InputGroup>
                    </TextField>

                    <div className="cipher-ai-model-field">
                      <div className="cipher-ai-model-control-row">
                        <ComboBox
                          className="cipher-ai-model-combobox"
                          selectedKey={selectedModelIsAvailable ? selectedModelId : null}
                          inputValue={modelInputValue}
                          onInputChange={setModelInputValue}
                          onSelectionChange={handleSelectModel}
                          defaultFilter={() => true}
                          menuTrigger="focus"
                          variant="secondary"
                          fullWidth
                        >
                          <Label className="cipher-settings-select-label">模型</Label>
                          <ComboBox.InputGroup className="cipher-ai-model-input-group">
                            <Input className="cipher-ai-model-input" placeholder="输入关键词筛选可用模型" />
                            <ComboBox.Trigger className="cipher-ai-model-trigger" aria-label="展开模型列表" />
                          </ComboBox.InputGroup>
                          <ComboBox.Popover className="cipher-settings-select-popover cipher-ai-model-popover">
                            {filteredModels.length > 0 ? (
                              <ListBox className="cipher-settings-select-listbox cipher-ai-model-list">
                                {filteredModels.map((model) => (
                                  <ListBox.Item aria-label={model.name} className="cipher-settings-select-option cipher-ai-model-option" key={model.id} id={model.id} textValue={model.name}>
                                  <ModelOptionContent model={model} />
                                  <ListBox.ItemIndicator className="cipher-settings-select-option-indicator" />
                                  </ListBox.Item>
                                ))}
                              </ListBox>
                            ) : (
                              <div className="cipher-ai-model-empty" role="status">没有符合条件的可用模型</div>
                            )}
                          </ComboBox.Popover>
                        </ComboBox>
                        <Tooltip delay={0}>
                          <Button className="cipher-ai-model-refresh" type="button" variant="outline" size="sm" isIconOnly onPress={() => void handleRefreshModels()} isDisabled={refreshingModels || !selectedProvider} aria-label="刷新模型列表">
                            <ArrowsRotateLeft className={refreshingModels ? 'cipher-ai-spin' : ''} height={18} width={18} />
                          </Button>
                          <Tooltip.Content>刷新模型列表</Tooltip.Content>
                        </Tooltip>
                      </div>
                      {selectedModel && <ModelCapabilityStrip model={selectedModel} />}
                      <p className="cipher-ai-model-source">
                        {providerModelSnapshot.status === 'refreshing'
                          ? '正在同步在线模型，当前显示缓存'
                          : providerModelSnapshot.status === 'failed'
                            ? '在线同步失败，继续使用缓存'
                            : providerModelSnapshot.source === 'remote'
                              ? '在线模型列表'
                              : providerModelSnapshot.source === 'cache'
                                ? '本地缓存'
                                : '内置模型目录'}
                      </p>
                    </div>

                    {selectedModelId && !selectedModelIsAvailable && <Alert className="cipher-ai-model-unavailable-alert" status="warning"><Alert.Content><Alert.Description>当前模型已下架或不可用，请重新选择。</Alert.Description></Alert.Content></Alert>}
                  </>
                )}
              </Card.Content>

              <Card.Footer className="cipher-ai-card-actions">
                <Button className="cipher-ai-test-button" type="button" variant="outline" size="sm" onPress={() => void handleTestConnection()} isDisabled={testingConnection || !selectedModelSelectionIsValid}>
                  <Sparkles width={16} height={16} />
                  {testingConnection ? '测试中…' : '测试连接'}
                </Button>
                <Button className="cipher-ai-save-button" variant="primary" size="sm" onPress={handleSave} isDisabled={saving || !selectedModelSelectionIsValid}>
                  {saving ? '保存中…' : '保存当前服务商'}
                </Button>
              </Card.Footer>
            </Card>

            <aside className="cipher-ai-summary-column">
              <Card className="cipher-ai-provider-summary-card">
                <Card.Header className="cipher-ai-provider-summary-header">
                  {selectedProvider && <AIProviderLogo alt={selectedProvider.displayName} providerId={selectedProvider.id} size={40} />}
                  <div className="cipher-ai-provider-summary-copy">
                    <Card.Title>{selectedProvider?.displayName ?? '未选择服务商'}</Card.Title>
                    <Card.Description>{selectedProvider?.description ?? '从目录中选择一个服务商'}</Card.Description>
                  </div>
                </Card.Header>
                <Card.Content>
                  <dl className="cipher-ai-provider-facts">
                    <div><dt>协议</dt><dd><Chip size="sm" variant="soft" color="accent"><Chip.Label>{selectedProvider ? PROTOCOL_LABELS[selectedProvider.protocol] ?? selectedProvider.protocol : '未选择'}</Chip.Label></Chip></dd></div>
                    <div><dt>模型</dt><dd>{selectedModel?.name ?? selectedModelId ?? '未选择'}</dd></div>
                    <div><dt>认证</dt><dd>{secretDraft ? '待保存' : credentialSaved ? '已保存' : '未保存'}</dd></div>
                    <div><dt>地址</dt><dd className="cipher-ai-provider-address" title={baseUrlOverride || selectedProvider?.baseUrl}>{baseUrlOverride || selectedProvider?.baseUrl || '未选择'}</dd></div>
                    {selectedProvider?.documentationUrl && (
                      <div><dt>官网</dt><dd><button className="cipher-ai-provider-doc-link" type="button" onClick={() => void settingsPlatform.ai.openExternal(selectedProvider.documentationUrl!)}>注册 / 获取 Key</button></dd></div>
                    )}
                  </dl>
                </Card.Content>
              </Card>

              <Alert className="cipher-ai-local-note" status="default">
                <Alert.Content>
                  <Alert.Title>本地保存</Alert.Title>
                  <Alert.Description>API 密钥仅保存在本地。连接测试与模型刷新会向当前服务商发起请求。</Alert.Description>
                </Alert.Content>
              </Alert>
            </aside>
          </div>
        )}

        {activeSubTab === 'prompts' && <PromptManagerPanel
          state={{
            styles: preferences.noteStyles ?? [],
            selectedNoteStyleId: preferences.selectedNoteStyleId ?? '',
            revision: preferences.noteStylesRevision ?? 0,
          }}
          onStateChange={(next: NoteStylesState) => onPreferencesChanged({
            ...preferences,
            noteStyles: next.styles,
            selectedNoteStyleId: next.selectedNoteStyleId,
            noteStylesRevision: next.revision,
          })}
        />}

        {activeSubTab === 'extensions' && (
          <section className="cipher-ai-extensions" aria-labelledby="cipher-ai-extensions-title">
            <header className="cipher-ai-extensions-header">
              <div>
                <h3 id="cipher-ai-extensions-title">扩展能力</h3>
                <p>这些功能不会影响视频提炼主流程，可以根据需要单独启用。</p>
              </div>
              <Chip size="sm" variant="soft" color="default"><Chip.Label>按需配置</Chip.Label></Chip>
            </header>

            <Tabs className="cipher-ai-extension-tabs" selectedKey={activeExtensionTab} onSelectionChange={(key) => setActiveExtensionTab(String(key) as ExtensionSubTab)}>
              <Tabs.ListContainer>
                <Tabs.List aria-label="扩展能力分类" className="cipher-ai-subnav">
                  {extensionTabs.map(({ id, label, ariaLabel, icon: Icon, experimental }) => (
                    <Tabs.Tab aria-label={ariaLabel} className="cipher-ai-subtab" key={id} id={id}>
                      <Icon height={17} width={17} />
                      <span>{label}</span>
                      {experimental && <span className="cipher-ai-experimental-badge">实验性</span>}
                      <Tabs.Indicator />
                    </Tabs.Tab>
                  ))}
                </Tabs.List>
              </Tabs.ListContainer>
            </Tabs>

            {!capSettings && <div className="cipher-ai-extension-loading" role="status">正在加载扩展能力配置…</div>}

            {capSettings && activeExtensionTab === 'semantic' && (
              <div className="cipher-ai-semantic-section" role="tabpanel" aria-label="语义检索配置">
                <div className="cipher-ai-extension-intro">
                  <strong>语义检索</strong>
                  <span>向量模型负责召回相关笔记片段，重排模型负责优化候选顺序。</span>
                </div>
                <div className="cipher-ai-semantic-grid">
                  <CapabilityPanel capability="vector" settings={capSettings} status={capStatus} error={capError} testing={capTesting} onSave={handleSaveCapability} onTest={handleTestCapability} />
                  <CapabilityPanel capability="rerank" settings={capSettings} status={capStatus} error={capError} testing={capTesting} onSave={handleSaveCapability} onTest={handleTestCapability} />
                </div>
              </div>
            )}

            {capSettings && activeExtensionTab === 'websearch' && (
              <div role="tabpanel" aria-label="联网检索配置">
                <CapabilityPanel capability="websearch" settings={capSettings} status={capStatus} error={capError} testing={capTesting} onSave={handleSaveCapability} onTest={handleTestCapability} />
              </div>
            )}

            {capSettings && activeExtensionTab === 'tts' && (
              <div role="tabpanel" aria-label="笔记朗读配置">
                <CapabilityPanel capability="tts" settings={capSettings} status={capStatus} error={capError} testing={capTesting} onSave={handleSaveCapability} onTest={handleTestCapability} />
              </div>
            )}

            {capSettings && activeExtensionTab === 'agent' && (
              <div className="cipher-ai-agent-panel" role="tabpanel" aria-label="本地智能体配置">
                <div className="cipher-ai-experimental-note">
                  <strong>实验性功能</strong>
                  <span>仅适合需要把笔记发送给本地 CLI 工具的高级用户，不会自动运行。</span>
                </div>
                <CapabilityPanel capability="agent" settings={capSettings} status={capStatus} error={capError} testing={capTesting} onSave={handleSaveCapability} onTest={handleTestCapability} />
              </div>
            )}
          </section>
        )}
      </div>
    </div>
  );
}

const CAPABILITY_FIELD_HINTS: Record<string, {
  provider?: string;
  endpointPlaceholder?: string;
  endpointHint?: string;
  modelPlaceholder?: string;
  modelHint?: string;
  voicePlaceholder?: string;
  voiceHint?: string;
  collectionHint?: string;
  dimensionsHint?: string;
}> = {
  tts: {
    endpointPlaceholder: 'https://api.stepfun.com/v1/audio/speech',
    endpointHint: '填写完整的语音合成接口地址（OpenAI /audio/speech 兼容）：请求体为 {model, voice, input}，使用 Bearer 认证，返回音频。',
    modelPlaceholder: '例如 stepaudio-2.5-tts / tts-1',
    modelHint: '服务商的语音合成模型 ID，以服务商文档为准。',
    voicePlaceholder: '例如 xiaochen / alloy',
    voiceHint: '朗读使用的音色 ID，以服务商音色列表为准。',
  },
  vector: {
    endpointPlaceholder: 'https://your-service/v1/semantic/search',
    endpointHint: '语义检索服务地址：检索 POST {model, collection, query, limit}；写入笔记片段 POST {model, collection, documents}。',
    modelPlaceholder: '例如 bge-m3',
    modelHint: '嵌入模型 ID，需与检索服务部署的模型一致。',
    collectionHint: '向量库集合名称，笔记片段按集合存放，默认 notes 即可。',
    dimensionsHint: '需与嵌入模型实际输出维度一致（如 bge-m3 为 1024）。',
  },
  rerank: {
    endpointPlaceholder: 'https://your-service/v1/rerank',
    endpointHint: '重排服务地址：POST {model, documents:[{id, text}]}，返回 {results:[{id, score}]}。',
    modelPlaceholder: '例如 bge-reranker-v2-m3',
    modelHint: '重排模型 ID，需与重排服务部署的模型一致。',
  },
};

const TTS_PROVIDER_SELECT_OPTIONS = TTS_PROVIDER_OPTIONS.map((provider) => ({
  value: provider.id,
  label: provider.label,
  description: provider.description,
  disabled: !provider.available,
}));

function CapabilityPanel({
  capability,
  settings,
  status,
  error,
  testing,
  onSave,
  onTest,
}: {
  capability: CapabilitySubTab;
  settings: CapabilitySettings;
  status: CapabilityStatus | null;
  error: string | null;
  testing: string | null;
  onSave: (cap: CapabilitySubTab, config: unknown, credential?: SecretInput) => Promise<boolean>;
  onTest: (cap: CapabilitySubTab) => void;
}) {
  const labels: Record<string, string> = {
    vector: '向量模型',
    rerank: '候选重排',
    websearch: '联网检索',
    tts: '笔记朗读（文字转语音）',
    image: '图片生成',
    agent: '本地智能体',
  };

  const descriptions: Record<string, string> = {
    vector: '召回与当前问题语义相关的笔记片段。',
    rerank: '对召回结果重新排序，提高最终匹配质量。',
    websearch: '按需补充来自互联网的实时检索结果。',
    tts: '将生成的笔记内容转换为可播放的语音。',
    image: '根据笔记内容生成配图。',
    agent: '把选定笔记交给本地 CLI 工具执行。',
  };

  const icons: Record<string, React.ElementType> = {
    vector: VectorCircle,
    rerank: Speedometer,
    websearch: Globe,
    tts: Display,
    image: Picture,
    agent: FaceRobot,
  };

  const configMap: Record<string, unknown> = {
    vector: settings.vector,
    rerank: settings.rerank,
    websearch: settings.webSearch,
    tts: settings.tts,
    image: settings.image,
    agent: settings.localAgent,
  };

  const statusMap: Record<string, CapabilityStatusItem | undefined> = {
    vector: status?.vector,
    rerank: status?.rerank,
    websearch: status?.webSearch,
    tts: status?.tts,
    image: status?.image,
    agent: status?.localAgent,
  };

  const config = configMap[capability] as Record<string, unknown>;
  const statusItem = statusMap[capability];
  const CapabilityIcon = icons[capability];
  const fieldId = (field: string) => `cipher-${capability}-${field}`;
  const [draft, setDraft] = useState(config);
  const [credentialDraft, setCredentialDraft] = useState('');
  const [showCredential, setShowCredential] = useState(false);
  const [revealedStoredCredential, setRevealedStoredCredential] = useState<string | null>(null);
  const [loadingStoredCredential, setLoadingStoredCredential] = useState(false);
  const [credentialRevealError, setCredentialRevealError] = useState<string | null>(null);
  const credentialRevealTimerRef = useRef<number | null>(null);
  const credentialRevealRequestRef = useRef(0);
  const [saving, setSaving] = useState(false);
  const supportsCredential = capability !== 'agent';
  const isTtsCapability = capability === 'tts';
  const ttsProviderId = resolveTtsProviderId(String(isTtsCapability ? draft.providerId ?? '' : ''));
  const ttsProvider = findTtsProvider(ttsProviderId);
  const ttsModels = ttsModelsFor(ttsProviderId);
  const ttsVoices = ttsVoicesFor(ttsProviderId);
  const ttsModel = findTtsModel(ttsProviderId, String(draft.model ?? ''));
  const ttsVoice = findTtsVoice(ttsProviderId, String(draft.voice ?? ''));
  const isXiaomiVoiceDesign = ttsProviderId === 'xiaomi' && draft.model === 'mimo-v2.5-tts-voicedesign';
  const isXiaomiVoiceClone = ttsProviderId === 'xiaomi' && draft.model === 'mimo-v2.5-tts-voiceclone';

  useEffect(() => { setDraft(config); }, [JSON.stringify(config)]);

  const clearCredentialRevealTimer = () => {
    if (credentialRevealTimerRef.current !== null) {
      window.clearTimeout(credentialRevealTimerRef.current);
      credentialRevealTimerRef.current = null;
    }
  };

  const concealStoredCredential = () => {
    credentialRevealRequestRef.current += 1;
    clearCredentialRevealTimer();
    setRevealedStoredCredential(null);
    setShowCredential(false);
    setLoadingStoredCredential(false);
  };

  useEffect(() => () => {
    credentialRevealRequestRef.current += 1;
    clearCredentialRevealTimer();
  }, []);

  useEffect(() => {
    concealStoredCredential();
    setCredentialRevealError(null);
  }, [capability, String(config.providerId ?? '')]);

  const handleFieldChange = (field: string, value: unknown) => {
    setDraft((prev) => ({ ...prev, [field]: value }));
  };

  const handleTtsProviderChange = (value: string) => {
    const provider = findTtsProvider(value);
    if (!provider?.available) return;
    concealStoredCredential();
    setCredentialRevealError(null);
    setDraft((prev) => ({
      ...prev,
      providerId: provider.id,
      ...(provider.endpoint !== undefined ? { endpoint: provider.endpoint } : {}),
      ...(provider.model !== undefined ? { model: provider.model } : {}),
      ...(provider.voice !== undefined ? { voice: provider.voice } : {}),
    }));
  };

  const handleCredentialChange = (value: string) => {
    if (revealedStoredCredential !== null) concealStoredCredential();
    setCredentialRevealError(null);
    setCredentialDraft(value);
  };

  const handleToggleCredentialVisibility = async () => {
    if (showCredential) {
      if (revealedStoredCredential !== null) concealStoredCredential();
      else setShowCredential(false);
      return;
    }

    const providerId = String(draft.providerId ?? '').trim();
    if (credentialDraft || capability !== 'tts' || !statusItem?.credentialReady || !providerId) {
      setShowCredential(true);
      return;
    }

    const requestId = credentialRevealRequestRef.current + 1;
    credentialRevealRequestRef.current = requestId;
    setLoadingStoredCredential(true);
    setCredentialRevealError(null);
    try {
      const apiKey = await settingsPlatform.ai.revealCredential('tts', providerId);
      if (credentialRevealRequestRef.current !== requestId) return;
      setRevealedStoredCredential(apiKey);
      setShowCredential(true);
      clearCredentialRevealTimer();
      credentialRevealTimerRef.current = window.setTimeout(() => {
        if (credentialRevealRequestRef.current === requestId) concealStoredCredential();
      }, 20_000);
    } catch (cause) {
      if (credentialRevealRequestRef.current === requestId) {
        setCredentialRevealError(`读取已保存凭据失败: ${readableCapabilityError(cause, '无法读取本地凭据。')}`);
      }
    } finally {
      if (credentialRevealRequestRef.current === requestId) setLoadingStoredCredential(false);
    }
  };

  const handleTtsModelChange = (value: string) => {
    const model = findTtsModel(ttsProviderId, value);
    const currentVoice = String(draft.voice ?? '').trim();
    let nextVoice = !model?.requiresVoice
      ? ''
      : model.defaultVoice && !findTtsVoice(ttsProviderId, currentVoice)
        ? model.defaultVoice
        : currentVoice;
    if (ttsProviderId === 'xiaomi' && value === 'mimo-v2.5-tts-voiceclone' && !isXiaomiVoiceCloneSample(nextVoice)) {
      nextVoice = '';
    }
    setDraft((prev) => ({ ...prev, model: value, voice: nextVoice }));
  };

  const handleSave = async () => {
    setSaving(true);
    const apiKey = credentialDraft.trim();
    const configToSave = isTtsCapability
      ? {
          ...draft,
          instructions: String(draft.instructions ?? '').trim(),
          speed: normalizeTtsSpeed(draft.speed),
        }
      : draft;
    const saved = await onSave(
      capability,
      configToSave,
      supportsCredential && apiKey ? { type: 'bearer', apiKey } : undefined,
    );
    if (saved) {
      setCredentialDraft('');
      concealStoredCredential();
    }
    setSaving(false);
  };

  return (
    <div className="cipher-capability-section">
      <header className="cipher-capability-card-header">
        <div className="cipher-capability-card-title">
          <span className="cipher-capability-card-icon" aria-hidden="true"><CapabilityIcon width={18} height={18} /></span>
          <div>
            <h3>{labels[capability]}</h3>
            <p>{descriptions[capability]}</p>
          </div>
        </div>
        {statusItem && (
          <div className="cipher-capability-status" aria-live="polite">
            {statusItem.configured ? (
              <span className="cipher-active-chip"><CircleCheck width={14} />配置完整</span>
            ) : (
              <span className="cipher-credential-missing"><CircleExclamation width={14} />配置待完善</span>
            )}
            {statusItem.credentialReady ? (
              <span className="cipher-credential-saved"><CircleCheck width={14} />凭据就绪</span>
            ) : (
              <span className="cipher-credential-missing"><CircleExclamation width={14} />凭据未设置</span>
            )}
          </div>
        )}
      </header>

      <div className="cipher-capability-toggle-row">
        <div className="cipher-capability-toggle-copy">
          <strong>启用此能力</strong>
          <span>关闭后保留当前配置，但不会在应用中调用。</span>
        </div>
        <Switch
          aria-label={`启用${labels[capability]}`}
          isSelected={Boolean(draft.enabled)}
          onChange={(selected) => handleFieldChange('enabled', selected)}
          className="cipher-capability-switch"
        >
          <Switch.Control className="cipher-capability-switch-control">
            <Switch.Thumb className="cipher-capability-switch-thumb" />
          </Switch.Control>
        </Switch>
      </div>

      <div className="cipher-capability-fields">
        {isTtsCapability ? (
          <div className="cipher-field-group cipher-capability-field-wide">
            <StyledSelect
              label="语音服务"
              value={ttsProviderId}
              options={TTS_PROVIDER_SELECT_OPTIONS}
              onChange={handleTtsProviderChange}
            />
            <span className="cipher-capability-secret-hint">{ttsProvider?.description ?? '选择服务商或自定义兼容接口。'}</span>
          </div>
        ) : (
          <div className="cipher-field-group">
            <label htmlFor={fieldId('provider')}>服务商标识</label>
            <input id={fieldId('provider')} type="text" autoComplete="off" placeholder="例如 tts-default" value={String(draft.providerId ?? '')} onChange={(e) => handleFieldChange('providerId', e.target.value)} />
            <span className="cipher-capability-secret-hint">{CAPABILITY_FIELD_HINTS[capability]?.provider ?? '本地配置的显示名称，用于区分不同服务商，可保持默认。'}</span>
          </div>
        )}

        <div className="cipher-field-group cipher-capability-field-wide">
          <label htmlFor={fieldId('endpoint')}>端点</label>
          <input
            id={fieldId('endpoint')}
            type="url"
            autoComplete="off"
            placeholder={ttsProviderId === 'xiaomi' ? XIAOMI_TTS_ENDPOINT : ttsProviderId === 'stepfun' ? STEPFUN_TTS_ENDPOINT : CAPABILITY_FIELD_HINTS[capability]?.endpointPlaceholder ?? 'https://api.example.com/v1'}
            value={String(draft.endpoint ?? '')}
            onChange={(e) => handleFieldChange('endpoint', e.target.value)}
          />
          <span className="cipher-capability-secret-hint">
            {ttsProviderId === 'xiaomi'
              ? '填写小米MiMo /v1 地址，系统会自动拼接 /chat/completions。'
              : ttsProviderId === 'stepfun'
                ? '填写阶跃星辰 /v1 地址，系统会自动拼接 /audio/speech。'
                : CAPABILITY_FIELD_HINTS[capability]?.endpointHint ?? '服务商 API 的基础地址，通常以 /v1 结尾。'}
          </span>
        </div>

        {'model' in draft && (
          isTtsCapability && ttsModels.length > 0 ? (
            <div className="cipher-field-group">
              <StyledSelect
                label="模型"
                value={String(draft.model ?? '')}
                options={ttsModels.map((model) => ({ value: model.id, label: model.label, description: model.description }))}
                onChange={handleTtsModelChange}
              />
              <span className="cipher-capability-secret-hint">{ttsModel?.description ?? '要调用的模型名称，以服务商文档为准。'}</span>
            </div>
          ) : (
            <div className="cipher-field-group">
              <label htmlFor={fieldId('model')}>模型</label>
              <input id={fieldId('model')} type="text" autoComplete="off" placeholder={CAPABILITY_FIELD_HINTS[capability]?.modelPlaceholder ?? '以服务商模型列表为准'} value={String(draft.model ?? '')} onChange={(e) => handleFieldChange('model', e.target.value)} />
              <span className="cipher-capability-secret-hint">{CAPABILITY_FIELD_HINTS[capability]?.modelHint ?? '要调用的模型名称，以服务商文档为准。'}</span>
            </div>
          )
        )}

        {'collection' in draft && (
          <div className="cipher-field-group">
            <label htmlFor={fieldId('collection')}>集合</label>
            <input id={fieldId('collection')} type="text" autoComplete="off" value={String(draft.collection ?? '')} onChange={(e) => handleFieldChange('collection', e.target.value)} />
            {CAPABILITY_FIELD_HINTS[capability]?.collectionHint && <span className="cipher-capability-secret-hint">{CAPABILITY_FIELD_HINTS[capability]?.collectionHint}</span>}
          </div>
        )}

        {'dimensions' in draft && (
          <div className="cipher-field-group">
            <label htmlFor={fieldId('dimensions')}>维度</label>
            <input id={fieldId('dimensions')} type="number" autoComplete="off" value={Number(draft.dimensions ?? 0)} onChange={(e) => handleFieldChange('dimensions', e.target.value ? Number(e.target.value) : null)} />
            {CAPABILITY_FIELD_HINTS[capability]?.dimensionsHint && <span className="cipher-capability-secret-hint">{CAPABILITY_FIELD_HINTS[capability]?.dimensionsHint}</span>}
          </div>
        )}

        {'maxResults' in draft && (
          <div className="cipher-field-group">
            <label htmlFor={fieldId('max-results')}>最大结果数</label>
            <input id={fieldId('max-results')} type="number" autoComplete="off" value={Number(draft.maxResults ?? 10)} onChange={(e) => handleFieldChange('maxResults', Number(e.target.value))} />
          </div>
        )}

        {'voice' in draft && (
          isTtsCapability && isXiaomiVoiceDesign ? (
            <div className="cipher-field-group">
              <label>音色</label>
              <div className="cipher-capability-static-value">不需要预置音色</div>
              <span className="cipher-capability-secret-hint">音色设计模型会根据语气/风格描述自动生成音色。</span>
            </div>
          ) : isTtsCapability && isXiaomiVoiceClone ? (
            <div className="cipher-field-group">
              <label htmlFor={fieldId('voice')}>音色样本</label>
              <input id={fieldId('voice')} type="text" autoComplete="off" placeholder="data:audio/mpeg;base64,... 或 data:audio/wav;base64,..." value={String(draft.voice ?? '')} onChange={(e) => handleFieldChange('voice', e.target.value)} />
              <span className="cipher-capability-secret-hint">必须使用 mp3/wav 样本的 Base64 Data URL。</span>
            </div>
          ) : isTtsCapability && ttsVoices.length > 0 ? (
            <div className="cipher-field-group">
              <StyledSelect
                label="音色"
                value={String(draft.voice ?? '')}
                options={ttsVoices.map((voice) => ({ value: voice.id, label: voice.label, description: `${voice.language} · ${voice.gender}` }))}
                onChange={(value) => handleFieldChange('voice', value)}
              />
              <span className="cipher-capability-secret-hint">{ttsVoice ? `${ttsVoice.language} · ${ttsVoice.gender} · ${ttsVoice.description}` : '朗读使用的音色，以服务商音色列表为准。'}</span>
            </div>
          ) : (
            <div className="cipher-field-group">
              <label htmlFor={fieldId('voice')}>音色</label>
              <input id={fieldId('voice')} type="text" autoComplete="off" placeholder={CAPABILITY_FIELD_HINTS[capability]?.voicePlaceholder ?? '以服务商音色列表为准'} value={String(draft.voice ?? '')} onChange={(e) => handleFieldChange('voice', e.target.value)} />
              <span className="cipher-capability-secret-hint">{CAPABILITY_FIELD_HINTS[capability]?.voiceHint ?? '朗读使用的音色，以服务商文档为准。'}</span>
            </div>
          )
        )}

        {isTtsCapability && (
          <div className="cipher-field-group cipher-capability-field-wide">
            <label htmlFor={fieldId('instructions')}>语气/风格指令</label>
            <textarea
              id={fieldId('instructions')}
              rows={3}
              maxLength={1000}
              autoComplete="off"
              placeholder="温柔、轻声、像微信语音一样自然，带一点笑意"
              value={String(draft.instructions ?? '')}
              onChange={(event) => handleFieldChange('instructions', event.target.value)}
            />
            <span className="cipher-capability-secret-hint">
              {ttsProviderId === 'xiaomi'
                ? '小米会把这里作为 user message 的自然语言控制；朗读文本会放在 assistant message。也可直接在正文里使用音频标签。'
                : ttsProviderId === 'stepfun'
                  ? (draft.model === 'stepaudio-2.5-tts'
                    ? '作为 instruction 发送给 StepAudio 2.5 TTS，上限 200 字，超出部分不会发送。'
                    : '当前阶跃模型不发送 instruction；如需语气控制请切换到 StepAudio 2.5 TTS。')
                  : '兼容接口是否支持风格指令取决于服务商；当前配置会保留此内容。'}
            </span>
          </div>
        )}

        {isTtsCapability && (
          <div className="cipher-field-group cipher-capability-field-wide">
            <label htmlFor={fieldId('speed')}>语速</label>
            <input
              id={fieldId('speed')}
              type="number"
              inputMode="decimal"
              min="0.5"
              max="2"
              step="0.1"
              value={String(draft.speed ?? 1)}
              onChange={(event) => handleFieldChange('speed', event.target.value)}
              onBlur={(event) => handleFieldChange('speed', normalizeTtsSpeed(event.target.value))}
            />
            <span className="cipher-capability-secret-hint">
              {ttsProviderId === 'xiaomi'
                ? '1 = 正常语速；小米会转成自然语言风格提示，不发送独立 speed 参数。'
                : ttsProviderId === 'stepfun'
                  ? '1 = 正常语速；阶跃星辰按 speed 参数发送，支持范围 0.5–2。'
                  : '1 = 正常语速；兼容接口按 speed 参数发送，支持范围 0.5–2。'}
            </span>
          </div>
        )}

        {'size' in draft && (
          <div className="cipher-field-group">
            <label htmlFor={fieldId('size')}>尺寸</label>
            <input id={fieldId('size')} type="text" autoComplete="off" value={String(draft.size ?? '')} onChange={(e) => handleFieldChange('size', e.target.value)} />
          </div>
        )}

        {'executable' in draft && (
          <div className="cipher-field-group cipher-capability-field-wide">
            <label htmlFor={fieldId('executable')}>可执行文件</label>
            <input id={fieldId('executable')} type="text" autoComplete="off" value={String(draft.executable ?? '')} onChange={(e) => handleFieldChange('executable', e.target.value)} />
          </div>
        )}

        {'arguments' in draft && (
          <div className="cipher-field-group cipher-capability-field-wide">
            <label htmlFor={fieldId('arguments')}>参数（逗号分隔）</label>
            <input
              id={fieldId('arguments')}
              type="text"
              autoComplete="off"
              value={Array.isArray(draft.arguments) ? (draft.arguments as string[]).join(', ') : ''}
              onChange={(e) => handleFieldChange('arguments', e.target.value.split(',').map((s) => s.trim()).filter(Boolean))}
            />
          </div>
        )}

        {'timeoutSeconds' in draft && (
          <div className="cipher-field-group">
            <label htmlFor={fieldId('timeout')}>超时（秒）</label>
            <input id={fieldId('timeout')} type="number" autoComplete="off" value={Number(draft.timeoutSeconds ?? 60)} onChange={(e) => handleFieldChange('timeoutSeconds', Number(e.target.value))} />
          </div>
        )}

        {supportsCredential && (
          <div className="cipher-field-group cipher-capability-field-wide cipher-capability-secret-field">
            <label htmlFor={fieldId('api-key')}>{labels[capability]} API 密钥</label>
            <div className="cipher-capability-secret-control">
              <input
                id={fieldId('api-key')}
                type={showCredential ? 'text' : 'password'}
                value={revealedStoredCredential ?? credentialDraft}
                onChange={(event) => handleCredentialChange(event.target.value)}
                autoComplete="new-password"
                spellCheck={false}
                placeholder={statusItem?.credentialReady
                  ? '••••••••••••（已保存，留空保持不变）'
                  : '输入 API Key'}
              />
              <button
                className="cipher-capability-secret-toggle"
                type="button"
                onClick={() => void handleToggleCredentialVisibility()}
                disabled={loadingStoredCredential}
                aria-label={loadingStoredCredential ? '正在读取 API 密钥' : showCredential ? '隐藏 API 密钥' : '显示 API 密钥'}
              >
                {showCredential ? <EyeSlash width={18} height={18} /> : <Eye width={18} height={18} />}
              </button>
            </div>
            <span className={credentialRevealError ? 'cipher-capability-secret-hint cipher-capability-secret-error' : 'cipher-capability-secret-hint'} role={credentialRevealError ? 'alert' : undefined}>
              {credentialRevealError ?? (statusItem?.credentialReady ? '已保存本地凭据；留空保存不会覆盖。' : '凭据仅保存在本机，不会显示在状态或日志中。')}
            </span>
          </div>
        )}
      </div>

      {error && <div role="alert" className="cipher-error-banner"><CircleExclamation width={16} /> {error}</div>}

      <div className="cipher-model-actions cipher-capability-actions">
        <Button className="cipher-capability-test-button" variant="outline" onClick={() => onTest(capability)} isDisabled={testing === capability || saving}>
          <Sparkles width={16} height={16} />
          {testing === capability ? '测试中…' : '测试连接'}
        </Button>
        <Button className="cipher-capability-save-button" variant="primary" onClick={() => void handleSave()} isDisabled={saving || testing === capability}>
          {saving ? '保存中…' : '保存配置'}
        </Button>
      </div>
    </div>
  );
}
