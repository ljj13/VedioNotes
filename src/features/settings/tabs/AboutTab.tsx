/**
 *关于页——显示应用版本、组件状态和开源声明。
 */

import {
  ArrowUpRightFromSquare,
  ArrowsRotateLeft,
  BookOpen,
  CircleCheck,
  CircleExclamation,
  LogoGithub,
  ShieldCheck,
} from '@gravity-ui/icons';
import { Alert, Button, Chip, Separator, Typography } from '@heroui/react';
import { useEffect, useState } from 'react';
import type { AboutSnapshot, AppUpdateInfo } from '../../../lib/types';
import { settingsPlatform } from '../../../platform/settings';
import { CIPHERTALK_SETTINGS_SOURCE } from '../sourceManifest';
import type { SettingsEntryProps } from '../settingsTypes';
import appLogo from '../../../assets/app-logo.png';

const PROJECT_URL = 'https://github.com/ljj13/VedioNotes';
const ISSUES_URL = 'https://github.com/ljj13/VedioNotes/issues';

/** AboutTab */
export default function AboutTab(_props: SettingsEntryProps) {
const [snapshot, setSnapshot] = useState<AboutSnapshot | null>(null);
const [loading, setLoading] = useState(true);
const [error, setError] = useState<string | null>(null);
const [updateInfo, setUpdateInfo] = useState<AppUpdateInfo | null>(null);
const [checkingUpdate, setCheckingUpdate] = useState(false);
const [updateError, setUpdateError] = useState<string | null>(null);

async function runUpdateCheck() {
  setCheckingUpdate(true);
  setUpdateError(null);
  try {
    setUpdateInfo(await settingsPlatform.about.checkForUpdate());
  } catch (cause) {
    setUpdateError(cause instanceof Error ? cause.message : String(cause));
  } finally {
    setCheckingUpdate(false);
  }
}

  useEffect(() => {
    settingsPlatform.about.getAboutSnapshot().then(setSnapshot).catch((cause) => {
      setError(`加载关于信息失败: ${cause instanceof Error ? cause.message : String(cause)}`);
    }).finally(() => setLoading(false));
  }, []);

  if (loading) return <div className="tab-content" role="status">正在加载关于信息...</div>;

  const currentYear = new Date().getFullYear();
  const updateDetails = snapshot ? [
    { label: '当前版本', value: `v${snapshot.appVersion}` },
    { label: '更新通道', value: 'GitHub Releases' },
    { label: '检查方式', value: '手动检查' },
  ] : [];

  return (
    <div className="tab-content cipher-about-panel">
      {error && <p role="alert" className="text-sm text-danger"><CircleExclamation width={16} className="inline" /> {error}</p>}
      {snapshot && (
        <>
          <section className="cipher-about-v2-hero">
            <img src={appLogo} alt="VedioNotes" className="cipher-about-v2-logo" aria-hidden="true" />
            <div className="cipher-about-v2-hero-copy">
              <div className="cipher-about-v2-title-row">
                <Typography.Heading level={2} className="text-2xl font-semibold text-foreground">VedioNotes</Typography.Heading>
                <Chip size="sm" variant="soft" className="cipher-about-version-chip">
                  <Chip.Label className="cipher-about-safe-copy">v{snapshot.appVersion}</Chip.Label>
                </Chip>
              </div>
              <Typography.Paragraph size="sm" color="muted" className="cipher-about-v2-description">
                把视频、字幕和音频整理成可检索、可追问的结构化笔记。
              </Typography.Paragraph>
              <div className="cipher-about-v2-badges">
<Chip
  size="sm"
  color={updateInfo?.hasUpdate ? 'warning' : updateInfo ? 'success' : 'default'}
  variant="soft"
>
  {updateInfo?.hasUpdate ? <CircleExclamation width={12} height={12} /> : <CircleCheck width={12} height={12} />}
  <Chip.Label>{updateInfo?.hasUpdate ? '有新版本' : updateInfo ? '已是当前版本' : '未检查更新'}</Chip.Label>
</Chip>
                <Chip size="sm" variant="secondary"><Chip.Label>本地数据</Chip.Label></Chip>
                <Chip size="sm" variant="secondary"><Chip.Label>免费软件</Chip.Label></Chip>
              </div>
            </div>
          </section>

          <Separator />

          <section className="cipher-about-v2-update-grid">
            <div className="cipher-about-v2-section-copy">
              <div className="cipher-about-v2-heading">
                <Typography.Heading level={3} className="text-lg font-semibold">软件更新</Typography.Heading>
                <Typography.Paragraph size="sm" color="muted">检查更新、下载新版本，并查看当前更新状态。</Typography.Paragraph>
              </div>
              {updateError && (
                <Typography.Paragraph size="sm" className="text-sm text-danger" role="alert">
                  {updateError}
                </Typography.Paragraph>
              )}
              {updateInfo?.hasUpdate ? (
                <Alert status="warning" className="cipher-about-v2-notice" aria-live="polite">
                  <Alert.Indicator className="cipher-about-v2-notice-indicator">
                    <CircleExclamation width={16} height={16} />
                  </Alert.Indicator>
                  <Alert.Content className="cipher-about-v2-notice-content">
                    <Alert.Title>新版本 v{updateInfo.latestVersion} 可用</Alert.Title>
                    {updateInfo.releaseNotes && (
                      <Alert.Description className="cipher-about-v2-notice-description">
                        {updateInfo.releaseNotes}
                      </Alert.Description>
                    )}
                  </Alert.Content>
                </Alert>
              ) : updateInfo ? (
                <Typography.Paragraph size="sm" color="muted" role="status">当前已是最新版本。</Typography.Paragraph>
              ) : (
                <Typography.Paragraph size="sm" color="muted">当前版本已安装。可以手动检查是否有新的稳定版本。</Typography.Paragraph>
              )}
              <div className="cipher-about-v2-update-actions">
                <Button
                  className="cipher-about-v2-action-button"
                  variant="outline"
                  onPress={() => void runUpdateCheck()}
                  isDisabled={checkingUpdate}
                >
                  <ArrowsRotateLeft width={16} height={16} />
                  {checkingUpdate ? '检查中...' : '检查更新'}
                </Button>
                {updateInfo?.hasUpdate && updateInfo.releaseUrl && (
                  <Button
                    className="cipher-about-v2-action-button"
                    variant="primary"
                    onPress={() => void settingsPlatform.about.openExternal(updateInfo.releaseUrl!)}
                  >
                    <ArrowUpRightFromSquare width={16} height={16} />
                    打开发布页
                  </Button>
                )}
              </div>
            </div>
            <dl className="cipher-about-v2-update-details">
              {updateDetails.map((detail) => (
                <div key={detail.label} className="cipher-about-v2-detail">
                  <dt>{detail.label}</dt>
                  <dd className="cipher-about-safe-copy">{detail.value}</dd>
                </div>
              ))}
            </dl>
          </section>

          <Separator />

          <section className="cipher-about-v2-links">
            <div className="cipher-about-v2-heading">
              <Typography.Heading level={3} className="text-lg font-semibold">项目与链接</Typography.Heading>
              <Typography.Paragraph size="sm" color="muted">项目仓库、本地文档与问题反馈。</Typography.Paragraph>
            </div>
            <div className="cipher-about-v2-link-grid">
              <Button variant="outline" className="cipher-about-v2-link-button cipher-about-v2-action-button" onPress={() => settingsPlatform.about.openExternal(PROJECT_URL)}>
                <LogoGithub width={16} height={16} />
                项目地址
                <ArrowUpRightFromSquare width={14} height={14} className="cipher-about-v2-link-end" />
              </Button>
              <Button variant="outline" className="cipher-about-v2-link-button cipher-about-v2-action-button" onPress={() => settingsPlatform.about.openDocumentation()}>
                <BookOpen width={16} height={16} />
                项目文档
                <ArrowUpRightFromSquare width={14} height={14} className="cipher-about-v2-link-end" />
              </Button>
              <Button variant="outline" className="cipher-about-v2-link-button cipher-about-v2-action-button" onPress={() => settingsPlatform.about.openExternal(ISSUES_URL)}>
                <ShieldCheck width={16} height={16} />
                问题反馈
                <ArrowUpRightFromSquare width={14} height={14} className="cipher-about-v2-link-end" />
              </Button>
            </div>
          </section>

          <section className="cipher-about-v2-footer">
            <Alert status="warning" className="cipher-about-v2-notice">
              <Alert.Indicator className="cipher-about-v2-notice-indicator"><CircleExclamation width={16} height={16} /></Alert.Indicator>
              <Alert.Content className="cipher-about-v2-notice-content">
                <Alert.Title>免费软件声明</Alert.Title>
                <Alert.Description>本软件免费提供。如发现未经授权的付费售卖或二次分发，请谨慎辨别，并优先从官方渠道获取。</Alert.Description>
              </Alert.Content>
            </Alert>
            <Typography.Paragraph size="xs" color="muted" className="cipher-about-v2-copyright">
              © {currentYear} VedioNotes. All rights reserved. 设置界面结构参考 {CIPHERTALK_SETTINGS_SOURCE.project}（{CIPHERTALK_SETTINGS_SOURCE.license}）。
            </Typography.Paragraph>
          </section>
        </>
      )}
    </div>
  );
}
