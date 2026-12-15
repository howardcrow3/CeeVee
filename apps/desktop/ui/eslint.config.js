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
  { files: ['**/*.mjs'], languageOptions: { globals: { process: 'readonly', console: 'readonly' } } },
  { ignores: ['src/lib/bindings.ts', 'build/', '.svelte-kit/', 'node_modules/'] }
);
