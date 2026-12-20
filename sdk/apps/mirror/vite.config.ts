import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { resolve, relative } from 'node:path';
import { createHash } from 'node:crypto';
import { defineConfig, type Plugin } from 'vite';

// Environment folders share the viewer's geometry and types without copying helpers into each folder.
export const environmentImports: Plugin = {
    name: 'environment-imports',
    enforce: 'pre',
    resolveId(source, importer) {
      if (!importer?.startsWith(resolve('../../../environments') + '/')) return;
      const helper = source.replace(/\.ts$/, '');
      if (['./kit', './index', './office-kit', './counter-kit', './runs', './bytes', '../person', '../quality'].includes(helper)) {
        const root = helper.startsWith('../') ? 'src/viewer/rooms' : 'src/rooms';
        return resolve(root, helper + '.ts');
      }
      return null;
    },
  };

// The bridge embeds dist/. Keep the entry name stable and serve the whole module graph offline.
export default defineConfig({
  base: './',
  plugins: [environmentImports, {
    name: 'mirror-asset-version',
    // Record content, not checkout times. The Python release build compares both
    // the viewer inputs and the files it will actually put in the package.
    writeBundle(options) {
      const files = (root: string) => existsSync(root)
        ? readdirSync(root, { recursive: true, withFileTypes: true })
            .filter(f => f.isFile() && !f.name.startsWith('.'))
            .map(f => resolve(f.parentPath, f.name)) : [];
      const hashes = (root: string, paths: string[]) => Object.fromEntries(paths.sort().map(path => {
        const data = readFileSync(path);
        const bytes = /\.(tsx?|jsx?|css|html|json|svg|txt)$/.test(path)
          ? data.toString('utf8').replaceAll('\r\n', '\n') : data;
        return [relative(root, path).replaceAll('\\', '/'), createHash('sha256').update(bytes).digest('hex')];
      }));
      const out = options.dir!;
      const inputs = ['vite.config.ts', 'index.html', 'package.json', 'package-lock.json',
        ...files('src'), ...files('public'), ...files('../../../sdk/apps/lamp-school/src/lamp'),
        ...files('../../../environments').filter(p =>
          /^[^/]+\/(environment\.json|room\/[^/]+\.ts)$/.test(relative('../../../environments', p).replaceAll('\\', '/')))];
      const outputs = files(out).filter(p => p !== resolve(out, 'mirror-build.json'));
      writeFileSync(resolve(out, 'mirror-build.json'), JSON.stringify({
        inputs: hashes('.', inputs), outputs: hashes(out, outputs),
      }, null, 2) + '\n');
    },
    // Version the entire module graph together. A lazy chunk can import
    // the entry again, and a different URL would start Mirror twice.
    generateBundle: {
      order: 'post',
      handler(_, bundle) {
        const index = bundle['index.html'];
        if (index?.type !== 'asset' || typeof index.source !== 'string') return;
        // Identify exactly which environment sources this viewer compiled. An edited
        // folder must never pass a render check against yesterday's lazy chunk.
        const sources: Record<string, string> = {};
        for (const id of this.getModuleIds()) {
          const path = relative(resolve('../../../environments'), id).replaceAll('\\', '/');
          if (/^[a-z0-9-]+\/room\/[^/]+\.ts$/.test(path)) {
            sources[path] = createHash('sha256').update(readFileSync(id, 'utf8').replaceAll('\r\n', '\n')).digest('hex');
          }
        }
        this.emitFile({ type: 'asset', fileName: 'room-sources.json', source: JSON.stringify(sources) });
        const hash = createHash('sha256');
        for (const name of Object.keys(bundle).sort()) {
          const file = bundle[name];
          if (file.type === 'chunk') hash.update(name).update(file.code);
        }
        const version = '?v=' + hash.digest('hex').slice(0, 12);
        for (const file of Object.values(bundle)) {
          if (file.type !== 'chunk') continue;
          for (const dep of Object.keys(bundle)) {
            if (bundle[dep].type !== 'chunk') continue;
            const url = './' + dep.slice('assets/'.length);
            file.code = file.code.replaceAll(JSON.stringify(url), JSON.stringify(url + version));
          }
        }
        index.source = index.source.replace('assets/mirror.js', 'assets/mirror.js' + version);
        const css = bundle['assets/mirror.css'];
        if (css?.type === 'asset') {
          const key = createHash('sha256').update(css.source).digest('hex').slice(0, 12);
          index.source = index.source.replace('assets/mirror.css', 'assets/mirror.css?v=' + key);
        }
      },
    },
  }],
  resolve: { dedupe: ['three'] },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    sourcemap: false,
    target: 'es2022',
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 1000,
    rollupOptions: {
      output: { entryFileNames: 'assets/mirror.js', chunkFileNames: 'assets/[name].js', assetFileNames: asset =>
        asset.names[0]?.startsWith('basis_transcoder.') ? 'assets/[name][extname]' : 'assets/[name]-[hash][extname]' },
    },
  },
  server: { host: '127.0.0.1', port: 5280, strictPort: true, fs: { allow: ['../..', '../../../environments'] } },
});
