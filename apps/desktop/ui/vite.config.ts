import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vitest/config';
import { svelteTesting } from '@testing-library/svelte/vite';

export default defineConfig({
  plugins: [sveltekit(), svelteTesting()],
  clearScreen: false,
  // The chat's system prompt is shared with the Rust evals, so it is read from the AI crate.
  server: { port: 5173, strictPort: true, fs: { allow: ['../../..'] } },
  test: { include: ['src/**/*.test.ts'], css: { include: [/\.css/] } }
});
