import { render } from '@testing-library/react';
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
});
