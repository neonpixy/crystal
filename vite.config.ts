import { defineConfig } from 'vite';
import { resolve } from 'path';

export default defineConfig({
  assetsInclude: ['**/*.wgsl'],
  build: {
    lib: {
      entry: resolve(__dirname, 'src/index.ts'),
      formats: ['es'],
      fileName: 'index',
    },
    outDir: 'dist',
    // Don't minify — consumers bundle their own apps
    minify: false,
    // Inline all dependencies (no external imports for shader ?raw etc.)
    rollupOptions: {
      // No externals — everything inlined including shaders
    },
  },
});
