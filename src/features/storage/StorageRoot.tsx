import { Button, Card } from '@heroui/react';
import { useEffect, useState, type ReactNode } from 'react';
import type { StorageLayoutSnapshot } from '../../lib/types';
import { settingsPlatform } from '../../platform/settings';
import { StorageProvider, useStorage } from './storageContext';
import './storage-migration.css';

function LegacyMigrationPrompt() {
  const { layout, requestLegacyMigration } = useStorage();

  useEffect(() => {
    if (layout.legacyMigrationAvailable || layout.status === 'legacy_migration_available') {
      void requestLegacyMigration();
    }
  }, [layout.legacyMigrationAvailable, layout.status, requestLegacyMigration]);

  return null;
}

function StorageSetup({ layout }: { layout: StorageLayoutSnapshot }) {
  const [root, setRoot] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const dataRoot = root ? `${root.replace(/[\\/]+$/, '')}\\VedioNotesData` : null;

  const choose = async () => {
    setError(null);
    try {
      const selected = await settingsPlatform.storage.chooseDirectory();
      if (selected) setRoot(selected);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const initialize = async () => {
    if (!dataRoot) return;
    setPending(true);
    setError(null);
    try {
      await settingsPlatform.storage.initializeStorageLayout(dataRoot);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setPending(false);
    }
  };

  return (
    <main className="storage-setup-screen">
      <Card className="storage-setup-card">
        <Card.Header>
          <div>
            <Card.Title>选择数据存放位置</Card.Title>
            <Card.Description>
              VedioNotes 不会静默写入系统盘。请选择一个可写的父目录，应用会在其中创建 VedioNotesData。
            </Card.Description>
          </div>
        </Card.Header>
        <Card.Content className="storage-setup-content">
          <dl className="storage-setup-defaults">
            <div><dt>应用数据</dt><dd><code>{layout.defaults.appDataDir}</code></dd></div>
            <div><dt>Markdown</dt><dd><code>{layout.defaults.markdownDir}</code></dd></div>
            <div><dt>诊断日志</dt><dd><code>{layout.defaults.logDir}</code></dd></div>
          </dl>
          <div className="storage-setup-selection">
            <strong>选定根目录</strong>
            <code>{dataRoot ?? '尚未选择'}</code>
          </div>
          {error && <p role="alert" className="storage-setup-error">{error}</p>}
        </Card.Content>
        <Card.Footer className="storage-setup-actions">
          <Button variant="outline" onPress={choose} isDisabled={pending}>选择存储根目录</Button>
          <Button variant="primary" onPress={initialize} isDisabled={!root || pending}>
            {pending ? '正在初始化…' : '确认并重新启动'}
          </Button>
        </Card.Footer>
      </Card>
    </main>
  );
}

export function StorageRoot({ children }: { children: ReactNode }) {
  const [layout, setLayout] = useState<StorageLayoutSnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void settingsPlatform.storage.getStorageLayout()
      .then(next => { if (active) setLayout(next); })
      .catch(cause => {
        if (active) setError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => { active = false; };
  }, []);

  if (error) {
    return (
      <main className="storage-setup-screen">
        <Card className="storage-setup-card">
          <Card.Header><Card.Title>无法读取存储配置</Card.Title></Card.Header>
          <Card.Content><p role="alert">{error}</p></Card.Content>
          <Card.Footer><Button variant="primary" onPress={() => window.location.reload()}>重新加载</Button></Card.Footer>
        </Card>
      </main>
    );
  }

  if (!layout) return <div className="storage-bootstrap-loading" role="status">正在确认本地存储位置…</div>;
  if (layout.status === 'storage_setup_required') return <StorageSetup layout={layout} />;

  return (
    <StorageProvider initialLayout={layout}>
      {children}
      <LegacyMigrationPrompt />
    </StorageProvider>
  );
}
