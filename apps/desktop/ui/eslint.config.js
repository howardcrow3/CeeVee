import js from '@eslint/js';
import svelte from 'eslint-plugin-svelte';
import ts from 'typescript-eslint';

export default ts.config(
  js.configs.recommended,
  ...ts.configs.recommended,
  ...svelte.configs['flat/recommended'],
  {
    files: ['**/*.svelte', '**/*.ts'],
    languageOptions: {
      parserOptions: { parser: ts.parser },
      globals: { window: 'readonly', document: 'readonly', localStorage: 'readonly', HTMLDivElement: 'readonly', HTMLElement: 'readonly', MouseEvent: 'readonly', KeyboardEvent: 'readonly', Node: 'readonly', Event: 'readonly', File: 'readonly', DragEvent: 'readonly', HTMLInputElement: 'readonly' }
    }
  },
  // Vendored from turtlebox-ui: plain browser JS, kept as shipped.
  { files: ['src/lib/turtlebox/**/*.js'], ignores: ['src/lib/turtlebox/tb-fly.js'], languageOptions: { globals: { window: 'readonly', setTimeout: 'readonly', clearTimeout: 'readonly', CustomEvent: 'readonly', matchMedia: 'readonly', performance: 'readonly', requestAnimationFrame: 'readonly', cancelAnimationFrame: 'readonly' } } },
  { files: ['src/lib/turtlebox/**'], rules: { '@typescript-eslint/no-unused-vars': 'off', 'svelte/prefer-svelte-reactivity': 'off' } },
  { files: ['**/*.mjs'], languageOptions: { globals: { process: 'readonly', console: 'readonly' } } },
  { ignores: ['src/lib/bindings.ts', 'build/', '.svelte-kit/', 'node_modules/'] }
);
