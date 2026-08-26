/// <reference types="vitest/config" />
import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  test: {
    environment: 'jsdom',
    pool: 'threads',
    globals: true,
    // The full React/settings matrix creates many concurrent jsdom workers on
    // Windows. Keep behavior assertions strict while allowing loaded CI and
    // developer machines enough time to finish real user-event sequences.
    testTimeout: 15_000,
    hookTimeout: 15_000,
    setupFiles: ['./tests/setup.ts'],
    // Standalone prototype checks are ordinary Node scripts, not Vitest
    // suites. Keep the production regression command scoped to React/TS.
    include: ['src/**/*.{test,spec}.{ts,tsx}', 'tests/**/*.{test,spec}.{ts,tsx}'],
  },
});
