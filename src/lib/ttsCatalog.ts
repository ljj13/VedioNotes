export type TtsProviderId = 'xiaomi' | 'doubao' | 'qwen' | 'stepfun' | 'custom';

export type TtsProviderOption = {
  id: TtsProviderId;
  label: string;
  description: string;
  available: boolean;
  endpoint?: string;
  model?: string;
  voice?: string;
};

export type TtsModelOption = {
  id: string;
  label: string;
  description: string;
  requiresVoice: boolean;
  defaultVoice?: string;
};

export type TtsVoiceOption = {
  id: string;
  label: string;
  language: string;
  gender: string;
  description: string;
};

export const XIAOMI_TTS_ENDPOINT = 'https://api.xiaomimimo.com/v1';
export const STEPFUN_TTS_ENDPOINT = 'https://api.stepfun.com/v1';

export const TTS_PROVIDER_OPTIONS: TtsProviderOption[] = [
  {
    id: 'xiaomi',
    label: '小米MiMo',
    description: 'api-key + /chat/completions + audio 参数，内置模型与预置音色。',
    available: true,
    endpoint: XIAOMI_TTS_ENDPOINT,
    model: 'mimo-v2.5-tts',
    voice: 'mimo_default',
  },
  {
    id: 'doubao',
    label: '火山引擎 / 豆包',
    description: '需要 Realtime WebSocket 协议，当前版本暂未接入。',
    available: false,
  },
  {
    id: 'qwen',
    label: '通义千问 / 百炼',
    description: '需要 Qwen-TTS Realtime WebSocket 协议，当前版本暂未接入。',
    available: false,
  },
  {
    id: 'stepfun',
    label: '阶跃星辰',
    description: '/audio/speech 协议，使用 Bearer API Key。',
    available: true,
    endpoint: STEPFUN_TTS_ENDPOINT,
    model: 'stepaudio-2.5-tts',
    voice: 'linjiajiejie',
  },
  {
    id: 'custom',
    label: '自定义兼容',
    description: 'OpenAI /audio/speech 兼容接口。',
    available: true,
  },
];

export const XIAOMI_TTS_MODELS: TtsModelOption[] = [
  {
    id: 'mimo-v2.5-tts',
    label: 'MiMo V2.5 TTS',
    description: '使用预置精品音色，支持自然语言与标签风格控制。',
    requiresVoice: true,
    defaultVoice: 'mimo_default',
  },
  {
    id: 'mimo-v2.5-tts-voicedesign',
    label: 'MiMo V2.5 TTS Voice Design',
    description: '通过描述自动生成音色，不使用预置音色。',
    requiresVoice: false,
  },
  {
    id: 'mimo-v2.5-tts-voiceclone',
    label: 'MiMo V2.5 TTS Voice Clone',
    description: '通过 mp3/wav 样本 Base64 Data URL 复刻音色。',
    requiresVoice: true,
  },
];

export const XIAOMI_TTS_VOICES: TtsVoiceOption[] = [
  { id: 'mimo_default', label: 'MiMo 默认', language: '随部署集群而异', gender: '自动', description: '中国集群默认为冰糖，其他集群默认为 Mia。' },
  { id: '冰糖', label: '冰糖', language: '中文', gender: '女性', description: '中文女声，适合自然日常语音。' },
  { id: '茉莉', label: '茉莉', language: '中文', gender: '女性', description: '中文女声，适合轻柔清晰表达。' },
  { id: '苏打', label: '苏打', language: '中文', gender: '男性', description: '中文男声，适合清爽口语。' },
  { id: '白桦', label: '白桦', language: '中文', gender: '男性', description: '中文男声，适合稳重叙述。' },
  { id: 'Mia', label: 'Mia', language: '英文', gender: '女性', description: '英文女声。' },
  { id: 'Chloe', label: 'Chloe', language: '英文', gender: '女性', description: '英文女声。' },
  { id: 'Milo', label: 'Milo', language: '英文', gender: '男性', description: '英文男声。' },
  { id: 'Dean', label: 'Dean', language: '英文', gender: '男性', description: '英文男声。' },
];

export const STEPFUN_TTS_MODELS: TtsModelOption[] = [
  { id: 'stepaudio-2.5-tts', label: 'StepAudio 2.5 TTS', description: '支持自然语言语气与情绪控制。', requiresVoice: true },
  { id: 'step-tts-2', label: 'Step TTS 2', description: '通用语音合成模型。', requiresVoice: true },
  { id: 'step-tts-mini', label: 'Step TTS Mini', description: '轻量语音合成模型，成本更低。', requiresVoice: true },
];

export const STEPFUN_TTS_VOICES: TtsVoiceOption[] = [
  { id: 'linjiajiejie', label: '邻家姐姐', language: '中文', gender: '女', description: '口播、情感陪伴、语音助手、视频配音。' },
  { id: 'linjiameimei', label: '邻家妹妹', language: '中文', gender: '女', description: '视频配音、口播、语音助手。' },
  { id: 'zhixingjiejie', label: '知性姐姐', language: '中文', gender: '女', description: '视频配音、口播、语音助手。' },
  { id: 'wenrounvsheng', label: '温柔女声', language: '中文', gender: '女', description: '有声书、情感陪伴。' },
  { id: 'tianmeinvsheng', label: '甜美女声', language: '中文', gender: '女', description: '情感陪伴、客服与业务办理。' },
  { id: 'qingchunshaonv', label: '清纯少女', language: '中文', gender: '女', description: '客服与业务办理、语音助手。' },
  { id: 'yuanqishaonv', label: '元气少女', language: '中文', gender: '女', description: '有声书、情感陪伴、语音助手。' },
  { id: 'jilingshaonv', label: '机灵少女', language: '中文', gender: '女', description: '语音助手、口播。' },
  { id: 'ruanmengnvsheng', label: '软萌女声', language: '中文', gender: '女', description: '情感陪伴、语音助手、视频配音。' },
  { id: 'youyanvsheng', label: '优雅女声', language: '中文', gender: '女', description: '视频配音。' },
  { id: 'lengyanyujie', label: '冷艳御姐', language: '中文', gender: '女', description: '视频配音。' },
  { id: 'shuangkuaijiejie', label: '爽快姐姐', language: '中文', gender: '女', description: '口播。' },
  { id: 'wenjingxuejie', label: '文静学姐', language: '中文', gender: '女', description: '口播。' },
  { id: 'wenroushunv', label: '温柔熟女', language: '中文', gender: '女', description: '客服与业务办理、口播、教育与培训。' },
  { id: 'jingdiannvsheng', label: '经典女声', language: '中文', gender: '女', description: '客服与业务办理、情感陪伴。' },
  { id: 'qinqienvsheng', label: '亲切女声', language: '中文', gender: '女', description: '口播。' },
  { id: 'qinhenvsheng', label: '亲和女声', language: '中文', gender: '女', description: '客服与业务办理、语音助手。' },
  { id: 'ganliannvsheng', label: '干练女声', language: '中文', gender: '女', description: '口播、语音助手。' },
  { id: 'huolinvsheng', label: '活力女声', language: '中文', gender: '女', description: '口播、语音助手。' },
  { id: 'elegantgentle-female', label: '气质温婉', language: '中文', gender: '女', description: '客服、口播、教育与培训、情感陪伴。' },
  { id: 'livelybreezy-female', label: '活力轻快', language: '中文', gender: '女', description: '情感陪伴、客服、教育与培训、营销。' },
  { id: 'lively-girl', label: 'Lively Girl', language: '中文', gender: '女', description: '有声书、视频配音。' },
  { id: 'cixingnansheng', label: '磁性男声', language: '中文', gender: '男', description: '有声书、情感陪伴。' },
  { id: 'wenrounansheng', label: '温柔男声', language: '中文', gender: '男', description: '口播、情感陪伴、客服、教育与培训。' },
  { id: 'wenrougongzi', label: '温柔公子', language: '中文', gender: '男', description: '情感陪伴、有声书。' },
  { id: 'zixinnansheng', label: '自信男声', language: '中文', gender: '男', description: '有声书、教育与培训、营销。' },
  { id: 'yuanqinansheng', label: '元气男声', language: '中文', gender: '男', description: '有声书、口播、客服。' },
  { id: 'shuangkuainansheng', label: '爽快男声', language: '中文', gender: '男', description: '口播、语音助手。' },
  { id: 'zhengpaiqingnian', label: '正派青年', language: '中文', gender: '男', description: '营销、有声书。' },
  { id: 'qingniandaxuesheng', label: '青年大学生', language: '中文', gender: '男', description: '口播。' },
  { id: 'boyinnansheng', label: '播音男声', language: '中文', gender: '男', description: '有声书、口播。' },
  { id: 'ruyananshi', label: '儒雅男士', language: '中文', gender: '男', description: '有声书、情感陪伴、口播。' },
  { id: 'shenchennanyin', label: '深沉男音', language: '中文', gender: '男', description: '情感陪伴、有声书。' },
  { id: 'vibrant-youth', label: 'Vibrant Youth', language: '中文', gender: '男', description: '有声书、视频配音。' },
  { id: 'soft-spoken-gentleman', label: 'Soft-spoken Gentleman', language: '中文', gender: '男', description: '情感陪伴、有声书。' },
  { id: 'magnetic-voiced-male', label: 'Magnetic-voiced Male', language: '中文', gender: '男', description: '有声书、视频配音。' },
];

export function findTtsProvider(providerId: string): TtsProviderOption | undefined {
  const value = String(providerId || '').trim();
  return TTS_PROVIDER_OPTIONS.find((option) => option.id === value);
}

export function resolveTtsProviderId(providerId: string): TtsProviderId {
  const value = String(providerId || '').trim();
  return value === 'mimo' ? 'xiaomi' : (findTtsProvider(value)?.id ?? 'custom');
}

export function ttsModelsFor(providerId: TtsProviderId): TtsModelOption[] {
  if (providerId === 'xiaomi') return XIAOMI_TTS_MODELS;
  if (providerId === 'stepfun') return STEPFUN_TTS_MODELS;
  return [];
}

export function ttsVoicesFor(providerId: TtsProviderId): TtsVoiceOption[] {
  if (providerId === 'xiaomi') return XIAOMI_TTS_VOICES;
  if (providerId === 'stepfun') return STEPFUN_TTS_VOICES;
  return [];
}

export function findTtsModel(providerId: TtsProviderId, model: string): TtsModelOption | undefined {
  const value = String(model || '').trim();
  return ttsModelsFor(providerId).find((option) => option.id === value);
}

export function findTtsVoice(providerId: TtsProviderId, voice: string): TtsVoiceOption | undefined {
  const value = String(voice || '').trim();
  return ttsVoicesFor(providerId).find((option) => option.id === value);
}

export function isXiaomiVoiceCloneSample(voice: string): boolean {
  return /^data:audio\/(?:mpeg|mp3|wav|x-wav);base64,/i.test(String(voice || '').trim());
}
