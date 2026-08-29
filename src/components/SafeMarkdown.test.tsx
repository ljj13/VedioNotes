import { render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import SafeMarkdown from './SafeMarkdown';

describe('SafeMarkdown', () => {
  it('renders Markdown while removing executable HTML and unsafe URLs', () => {
    const { container } = render(<SafeMarkdown content={'# 标题\n\n<script>alert(1)</script>\n\n[危险](javascript:alert(2))\n\n<img src=x onerror="alert(3)">'} />);
    expect(container.querySelector('h1')?.textContent).toBe('标题');
    expect(container.querySelector('script')).toBeNull();
    expect(container.querySelector('[onerror]')).toBeNull();
    const unsafeLink = Array.from(container.querySelectorAll('a')).find((link) => /^javascript:/i.test(link.getAttribute('href') ?? ''));
    expect(unsafeLink).toBeUndefined();
  });

  it('renders a pipe table as semantic table elements', () => {
    render(<SafeMarkdown content={'| 工具 | 平均分 | 说明 |\n| :--- | ---: | --- |\n| Mark it down | 83 | 速度极快 |\n| MinerU | 79.1 | 更像重型管线 |'} />);

    const table = screen.getByRole('table');
    expect(within(table).getAllByRole('columnheader').map((cell) => cell.textContent)).toEqual([
      '工具',
      '平均分',
      '说明',
    ]);
    expect(within(table).getByRole('cell', { name: 'Mark it down' })).toBeTruthy();
    expect(within(table).getByRole('cell', { name: '79.1' })).toBeTruthy();
  });
});
