import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { cloudflare } from '@cloudflare/vite-plugin'
import tailwindcss from '@tailwindcss/vite'
import { tanstackRouter } from '@tanstack/router-plugin/vite'
import react from '@vitejs/plugin-react'
import { defineConfig, type Plugin } from 'vite'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const repoRoot = path.resolve(__dirname, '../..')
const docsDir = path.join(repoRoot, 'docs')
const lexiconsDir = path.join(repoRoot, 'lexicons')

function collectJsonFiles(dir: string, prefix = ''): string[] {
  if (!fs.existsSync(dir)) return []
  const entries = fs.readdirSync(dir, { withFileTypes: true })
  const results: string[] = []
  for (const entry of entries) {
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name
    const full = path.join(dir, entry.name)
    if (entry.isDirectory()) {
      results.push(...collectJsonFiles(full, rel))
    } else if (entry.isFile() && entry.name.endsWith('.json')) {
      results.push(rel)
    }
  }
  return results.sort()
}

function renderLexiconsIndexHtml(files: string[]): string {
  const items = files
    .map((rel) => {
      const id = `com.onquilt.${rel.replace(/\.json$/, '').replace(/\//g, '.')}`
      return `      <li><a href="./${rel}"><code>${id}</code><span>${rel}</span></a></li>`
    })
    .join('\n')

  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>com.onquilt.* — Quilt ATProto Lexicons</title>
  <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
  <link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500;600&family=Instrument+Serif&display=swap" rel="stylesheet" />
  <style>
    :root { color-scheme: dark; }
    body {
      margin: 0;
      font-family: ui-sans-serif, system-ui, -apple-system, sans-serif;
      background: #081426;
      color: #f1f5f9;
      line-height: 1.6;
    }
    main { max-width: 780px; margin: 0 auto; padding: 48px 24px 72px; }
    header { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: 12px; margin-bottom: 24px; }
    h1 { margin: 0; font-family: 'Instrument Serif', Georgia, serif; font-size: 2.25rem; font-weight: 400; letter-spacing: -0.01em; }
    nav a { color: #38a1ff; text-decoration: none; font-size: 0.9rem; margin-left: 16px; }
    nav a:hover { text-decoration: underline; }
    p { color: #94a3b8; margin-top: 0; }
    ul { list-style: none; padding: 0; margin: 28px 0 0; display: grid; gap: 10px; }
    li a {
      display: flex;
      justify-content: space-between;
      align-items: center;
      padding: 12px 16px;
      border-radius: 10px;
      border: 1px solid #1e3a5f;
      background: #0f213b;
      color: #e2e8f0;
      text-decoration: none;
      transition: border-color 150ms ease, background 150ms ease;
    }
    li a:hover { border-color: #38a1ff; background: #152c4e; }
    code { font-family: 'IBM Plex Mono', ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.92rem; color: #22d3a6; }
    li a span { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.8rem; color: #94a3b8; }
  </style>
</head>
<body>
  <main>
    <header>
      <h1>com.onquilt.* Lexicons (${files.length})</h1>
      <nav>
        <a href="/spec/">← Spec v0.1</a>
        <a href="/">onquilt.com</a>
      </nav>
    </header>
    <p>Draft ATProto Lexicon 1 schemas defining Quilt identity, devices, private Spaces ACLs, grants, and public ingress.</p>
    <ul>
${items}
    </ul>
  </main>
</body>
</html>
`
}

function copyDirRecursive(src: string, dest: string) {
  if (!fs.existsSync(src)) return
  fs.mkdirSync(dest, { recursive: true })
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const srcPath = path.join(src, entry.name)
    const destPath = path.join(dest, entry.name)
    if (entry.isDirectory()) {
      copyDirRecursive(srcPath, destPath)
    } else if (entry.isFile()) {
      fs.copyFileSync(srcPath, destPath)
    }
  }
}

/**
 * Serves and bundles the repository's single-source-of-truth W3C ReSpec
 * (docs/index.html + docs/spec.md) and ATProto Lexicon schemas (lexicons/)
 * under /spec/document.html, /spec/spec.md, and /lexicons/ without duplicating
 * them in apps/landing/public.
 */
function quiltSpecPlugin(): Plugin {
  let resolvedOutDir = path.resolve(__dirname, 'dist/client')

  return {
    name: 'quilt-spec-embed',
    configResolved(config) {
      const clientOut = config.environments?.client?.build?.outDir
      const baseOut = clientOut || config.build.outDir || 'dist'
      resolvedOutDir = path.isAbsolute(baseOut)
        ? baseOut
        : path.resolve(config.root, baseOut)
    },
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const rawUrl = req.url ?? ''
        const pathname = rawUrl.split('?')[0]

        if (pathname === '/spec/document.html') {
          const filePath = path.join(docsDir, 'index.html')
          if (fs.existsSync(filePath)) {
            res.setHeader('Content-Type', 'text/html; charset=utf-8')
            res.end(fs.readFileSync(filePath))
            return
          }
        }

        if (pathname === '/spec/spec.md') {
          const filePath = path.join(docsDir, 'spec.md')
          if (fs.existsSync(filePath)) {
            res.setHeader('Content-Type', 'text/markdown; charset=utf-8')
            res.end(fs.readFileSync(filePath))
            return
          }
        }

        if (pathname === '/lexicons/com/onquilt' || pathname === '/lexicons/com/onquilt/') {
          const onquiltDir = path.join(lexiconsDir, 'com/onquilt')
          const files = collectJsonFiles(onquiltDir)
          res.setHeader('Content-Type', 'text/html; charset=utf-8')
          res.end(renderLexiconsIndexHtml(files))
          return
        }

        if (pathname.startsWith('/lexicons/')) {
          const relPath = pathname.slice('/lexicons/'.length)
          const candidate = path.resolve(lexiconsDir, relPath)
          if (
            candidate.startsWith(lexiconsDir + path.sep) &&
            fs.existsSync(candidate) &&
            fs.statSync(candidate).isFile()
          ) {
            res.setHeader('Content-Type', 'application/json; charset=utf-8')
            res.end(fs.readFileSync(candidate))
            return
          }
        }

        next()
      })
    },
    closeBundle() {
      const specOut = path.join(resolvedOutDir, 'spec')
      fs.mkdirSync(specOut, { recursive: true })

      const indexSrc = path.join(docsDir, 'index.html')
      const specSrc = path.join(docsDir, 'spec.md')
      if (fs.existsSync(indexSrc)) {
        fs.copyFileSync(indexSrc, path.join(specOut, 'document.html'))
      }
      if (fs.existsSync(specSrc)) {
        fs.copyFileSync(specSrc, path.join(specOut, 'spec.md'))
      }

      const lexOut = path.join(resolvedOutDir, 'lexicons')
      copyDirRecursive(lexiconsDir, lexOut)

      const onquiltDir = path.join(lexiconsDir, 'com/onquilt')
      const files = collectJsonFiles(onquiltDir)
      const onquiltOut = path.join(lexOut, 'com/onquilt')
      fs.mkdirSync(onquiltOut, { recursive: true })
      fs.writeFileSync(
        path.join(onquiltOut, 'index.html'),
        renderLexiconsIndexHtml(files),
        'utf-8',
      )
    },
  }
}

export default defineConfig({
  resolve: {
    alias: {
      '@': path.resolve(__dirname, 'src'),
    },
  },
  plugins: [
    tanstackRouter({
      target: 'react',
      autoCodeSplitting: true,
    }),
    react(),
    tailwindcss(),
    cloudflare(),
    quiltSpecPlugin(),
  ],
})
