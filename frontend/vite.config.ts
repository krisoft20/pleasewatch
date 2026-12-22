import { sveltekit } from '@sveltejs/kit/vite';
import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vite';

const API_URL = process.env.PW_API_URL ?? 'http://localhost:3000';

export default defineConfig({
    plugins: [
        tailwindcss(),
        sveltekit({
            preprocess: vitePreprocess(),
            adapter: adapter({
                pages: 'build',
                assets: 'build',
                fallback: 'index.html',
                precompress: false,
                strict: true
            })
        })
    ],
    build: {
        sourcemap: false
    },
    server: {
        proxy: {
            '/api': {
                target: API_URL,
                changeOrigin: false
            },
            '/ws': {
                target: API_URL,
                ws: true
            }
        }
    }
});
