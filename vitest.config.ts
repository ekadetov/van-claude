import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    include: ['**/*.test.ts'],
    exclude: ['node_modules/**', 'ui/node_modules/**', 'src-tauri/**'],
    globals: true,
    environment: 'node',
  },
});
