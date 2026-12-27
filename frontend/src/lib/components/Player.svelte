<script lang="ts">
    import { onMount, onDestroy, tick, untrack } from 'svelte';
    import { fly, fade } from 'svelte/transition';
    import type Hls from 'hls.js';
    import { loadHls } from '#lib/lazyPlayer.ts';
    import type { MediaSubtitle, EpisodeRecord, TmdbEpisode } from '#lib/types.ts';
    import { api } from '#lib/api.ts';
    import EpisodeDrawer from './player/EpisodeDrawer.svelte';
    import AudioSubsPanel from './player/AudioSubsPanel.svelte';
    import PlayerGlow from './player/PlayerGlow.svelte';
    import PlayerHelp from './player/PlayerHelp.svelte';
    import PlayerSettingsPanel from './player/PlayerSettingsPanel.svelte';
    import HoldPill from './player/HoldPill.svelte';
    import PlayTime from './player/PlayTime.svelte';
    import PlayerOpening from './player/PlayerOpening.svelte';
    import PlayerRing from './player/PlayerRing.svelte';
    import LiveSourcePanel from './player/LiveSourcePanel.svelte';
    import ClipPanel from './player/ClipPanel.svelte';
    import WatchTogetherPanel from './player/WatchTogetherPanel.svelte';
    import NextEpisodeOverlay from './player/NextEpisodeOverlay.svelte';
    import CreditsOverlay from './player/CreditsOverlay.svelte';
    import LearnWord from './player/LearnWord.svelte';
    import { learn } from '#lib/learn.svelte.ts';
    import { bcp47Of, englishName, iso1Of } from '#lib/langs.ts';
    import { canEvenSound, EvenSound } from '#lib/evenSound.ts';
    import { fmtClock } from '#lib/duration.ts';
    import { prefersReducedMotion } from 'svelte/motion';
    import { i18n, plural, t, UI_LANGS } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import {
        afterBreak,
        BREAK,
        FIT_CHOICES,
        fmtDelay,
        fmtSpeed,
        HOLD_CONTROLS_MS,
        HOLD_SPEED,
        keep,
        PINCH,
        PLAYER_KEYS,
        REPLAY,
        SPEED,
        SPEED_KEY_STEP,
        SUB_DELAY,
        VOLUME_STEP,
        type PanelName
    } from '#lib/player.ts';
    import { keyBind, withKey, type PlayerAction } from '#lib/shortcuts.ts';
    import CueBar from './player/CueBar.svelte';
    import CueButton from './player/CueButton.svelte';

    import Icon, { type IconName } from './Icon.svelte';
    import Ring from './Ring.svelte';

    import {
        watchTogether,
        setRemoteCallbacks,
        setOnChatMessage,
        joinSession,
        leaveSession,
        sendPlay,
        sendPause,
        sendSeek,
        sendChat,
        sendBuffering,
        expectedPosition
    } from '#lib/stores/watchTogether.ts';
    import type { ChatMessage } from '#lib/stores/watchTogether.ts';

    let {
        src,
        mediaId = '',
        showMediaId = '',
        currentSeason = 0,
        currentEpisodeNum = 0,
        subtitles = [],
        title = '',
        episodeLabel = null,
        releaseName = null,
        resumePosition = 0,
        episodes = [],
        tmdbEpisodes = [],
        currentEpisodeId = null,
        onProgress,
        onEpisodeSelect,
        onBack,
        onNextEpisode = null,
        subUrlBuilder = null,
        partyMode = false,
        episodeProgress = new Map(),
        introStart = null,
        introEnd = null,
        creditsStart = null,
        tmdbId = null,
        posterUrl = null,
        onStreamError = null,
        live = false,
        sourceName = '',
        sourceMirrors = false
    }: {
        src: string;
        mediaId?: string;
        showMediaId?: string;
        currentSeason?: number;
        currentEpisodeNum?: number;
        subtitles?: MediaSubtitle[];
        title?: string;
        episodeLabel?: string | null;
        releaseName?: string | null;
        resumePosition?: number;
        episodes?: EpisodeRecord[];
        tmdbEpisodes?: TmdbEpisode[];
        currentEpisodeId?: string | null;
        onProgress?: (position: number, duration: number) => void;
        onEpisodeSelect?: (ep: EpisodeRecord) => void;
        onBack?: () => void;
        onNextEpisode?: (() => void) | null;
        subUrlBuilder?: ((sub: MediaSubtitle) => string) | null;
        partyMode?: boolean;
        episodeProgress?: Map<string, import('#lib/types.ts').WatchProgress>;
        introStart?: number | null;
        introEnd?: number | null;
        creditsStart?: number | null;
        onStreamError?: (() => void) | null;
        sourceName?: string;
        sourceMirrors?: boolean;
        live?: boolean;
        tmdbId?: number | null;
        posterUrl?: string | null;
    } = $props();
    let videoEl = $state<HTMLVideoElement | null>(null);
    let containerEl = $state<HTMLDivElement | null>(null);
    let seekBarEl = $state<HTMLDivElement | null>(null);
    let seekTrackEl = $state<HTMLDivElement | null>(null);
    let volumeBarEl = $state<HTMLDivElement | null>(null);
    let volumeDragging = $state(false);
    let playing = $state(false);
    let currentTime = $state(0);
    let duration = $state(0);
    let buffered = $state(0);
    let volume = $state(1);
    let muted = $state(false);
    let waiting = $state(true);
    /** Until the first picture of a film or an episode. */
    let opening = $state(true);
    let controlsVisible = $state(true);
    let controlsTimer: ReturnType<typeof setTimeout>;
    let isFullscreen = $state(false);
    const isIPhone = typeof navigator !== 'undefined' && /iPhone|iPod/.test(navigator.userAgent);
    let panel = $state<PanelName | null>(null);
    /** The chat is drawn over a playing picture, the other panels hold the controls on screen. */
    const menuOpen = $derived(panel !== null && panel !== 'chat');
    const showChat = $derived(panel === 'chat');
    let levels = $state<{ i: number; label: string; meta: string }[]>([]);
    let activeLevel = $state(-1);
    const VOLUME_NOTE_MS = 900;
    let showVolume = $state(false);
    /** Level shown over the picture after a key press, when the slider is closed. */
    let volumeNote = $state(false);
    let volumeNoteTimer: ReturnType<typeof setTimeout> | undefined;
    let glow = $state(localStorage.getItem(PLAYER_KEYS.glow) !== 'false');
    let glowNote = $state(false);
    let glowNoteTimer: ReturnType<typeof setTimeout> | undefined;
    let selectedSubIndex = $state(-1);
    let audioTracks = $state<{ id: string; label: string; language: string; codec?: string }[]>([]);
    let selectedAudioIndex = $state(0);
    let audioTracksLoaded = false;
    let videoFit = $state<'contain' | 'cover' | 'fill'>(
        (localStorage.getItem('player-fit') as any) || ('ontouchend' in window ? 'cover' : 'contain')
    );
    let subSize = $state(localStorage.getItem('player-sub-size') || 'medium');
    let subColor = $state(localStorage.getItem('player-sub-color') || 'white');
    let subBg = $state(localStorage.getItem('player-sub-bg') || 'transparent');
    let subBgColor = $state(localStorage.getItem('player-sub-bg-color') || 'black');
    let subBgOpacity = $state(localStorage.getItem('player-sub-bg-opacity') || '75');
    let subBgJoin = $state(localStorage.getItem('player-sub-bg-join') === 'true');
    let subSync = $state(parseFloat(localStorage.getItem('player-sub-sync') || '0'));
    const LEARN_MODE_KEY = 'player-learn';
    const LEARN_PAUSE_KEY = 'player-learn-pause';
    let learnMode = $state(localStorage.getItem(LEARN_MODE_KEY) === 'true');
    let learnAutoPause = $state(localStorage.getItem(LEARN_PAUSE_KEY) === 'true');
    let subYOffset = $state(parseInt(localStorage.getItem('player-sub-y') || ('ontouchend' in window ? '-30' : '0')));
    let subCacheBust = $state(Date.now());
    let showShareModal = $state(false);
    let shareCode = $state('');
    let clipMode = $state(false);
    let clipStart = $state(0);
    let clipEnd = $state(0);
    let clipSubsOn = $state(true);
    let clipCreating = $state(false);
    let clipUrl = $state('');
    let clipFailed = $state(false);
    let chatInput = $state('');
    let unreadCount = $state(0);
    let chatToasts = $state<ChatMessage[]>([]);
    let chatScrollEl: HTMLDivElement | undefined = $state();
    let chatInputEl: HTMLInputElement | undefined = $state();
    let kbOffset = $state(0);
    let subUploadFile = $state<File | null>(null);
    let subUploadLabel = $state('');
    let subUploadLang = $state('en');
    let subUploading = $state(false);
    let subFileInput: HTMLInputElement;
    let subSearchMode = $state(false);
    let subSearchLang = $state(
        typeof localStorage !== 'undefined' ? localStorage.getItem('player-sub-search-lang') || 'en' : 'en'
    );
    $effect(() => {
        try {
            localStorage.setItem('player-sub-search-lang', subSearchLang);
        } catch {}
    });
    let subSearchResults = $state<import('#lib/types.ts').SubSearchResult[]>([]);
    let subSearching = $state(false);
    let subSearched = $state(false);
    let subDownloading = $state<string | null>(null);
    let subJobLabel = $state<string | null>(null);
    let aiTranslating = $state(false);
    let aiTranslateErr = $state<string | null>(null);

    async function runAiTranslate() {
        if (!mediaId || aiTranslating) return;
        aiTranslating = true;
        aiTranslateErr = null;
        subJobLabel = t('player.sub_translating');
        try {
            const sub = await api.aiTranslateSub(mediaId, subSearchLang);
            subtitles = await api.listSubtitles(mediaId);
            const idx = subtitles.findIndex((s) => s.id === sub.id);
            if (idx >= 0) selectSubtitle(idx);
            subSearched = false;
            subSearchResults = [];
        } catch (e: any) {
            console.error('[subs] ai translate failed:', e);
            aiTranslateErr = e?.message || String(e);
        } finally {
            aiTranslating = false;
            subJobLabel = null;
        }
    }
    let syncMethod = $state<'ffsubsync' | 'alass' | 'whisper'>(
        typeof localStorage !== 'undefined'
            ? ((localStorage.getItem('player-sync-method') as 'ffsubsync' | 'alass' | 'whisper') ?? 'ffsubsync')
            : 'ffsubsync'
    );
    $effect(() => {
        try {
            localStorage.setItem('player-sync-method', syncMethod);
        } catch {}
    });
    let syncing = $state<string | null>(null);
    let syncErr = $state<string | null>(null);
    let seeking = $state(false);
    let seekPreviewTime = $state(0);
    let seekHovering = $state(false);
    let showPlayFlash = $state<'play' | 'pause' | null>(null);
    let layoutMode = $state<'auto' | 'mobile' | 'desktop'>(
        (localStorage.getItem('player-layout-mode') as 'auto' | 'mobile' | 'desktop') || 'auto'
    );
    let autoNextEpisode = $state(localStorage.getItem('player-auto-next') !== 'false');
    let autoSkipIntro = $state(localStorage.getItem('player-auto-skip-intro') === 'true');
    let useNativeIOSFs = $state(
        localStorage.getItem('player-ios-native-fs') === null
            ? isIPhone
            : localStorage.getItem('player-ios-native-fs') === 'true'
    );
    let currentSpeed = $state(1);
    let skipDuration = $state(parseInt(localStorage.getItem('player-skip-duration') || '5'));

    function setSpeed(s: number) {
        if (videoEl) {
            videoEl.playbackRate = s;
            // playbackRate is back at the default after every load
            videoEl.defaultPlaybackRate = s;
            currentSpeed = s;
        }
    }
    let windowWidth = $state(typeof window !== 'undefined' ? window.innerWidth : 1024);
    let windowHeight = $state(typeof window !== 'undefined' ? window.innerHeight : 768);
    let isTouch = $state(typeof window !== 'undefined' && (navigator.maxTouchPoints ?? 0) > 0);
    let isMobile = $derived(
        layoutMode === 'mobile'
            ? true
            : layoutMode === 'desktop'
              ? false
              : windowWidth < 640 || (isTouch && Math.min(windowWidth, windowHeight) < 500)
    );
    let introSkipped = $state(false);
    let showSkipIntro = $derived(
        !introSkipped &&
            introStart != null &&
            introEnd != null &&
            currentTime >= introStart - 1 &&
            currentTime < introEnd &&
            introEnd - introStart >= 10
    );

    let nextEpisode = $derived(() => {
        if (!currentEpisodeId || episodes.length === 0) return null;
        const current = episodes.find((e) => e.id === currentEpisodeId);
        if (!current) return null;
        const next = episodes.find(
            (e) => e.season === current.season && e.episode === current.episode + 1 && e.status === 'ready'
        );
        if (next) return next;
        return episodes.find((e) => e.season === current.season + 1 && e.episode === 1 && e.status === 'ready') || null;
    });

    let creditsDismissed = $state(false);
    const showCreditsOverlay = $derived(
        !creditsDismissed &&
            creditsStart != null &&
            duration > 0 &&
            currentTime >= creditsStart &&
            currentTime < duration - 2
    );
    const creditsHasNext = $derived(!!onNextEpisode && !!nextEpisode());

    function skipCredits() {
        if (videoEl && duration > 0) {
            const target = Math.max(0, duration - 1.5);
            videoEl.currentTime = target;
            currentTime = target;
            sendSeek(target);
        }
        creditsDismissed = true;
    }

    function creditsNextEpisode() {
        creditsDismissed = true;
        if (onNextEpisode) onNextEpisode();
    }

    $effect(() => {
        void creditsStart;
        creditsDismissed = false;
    });

    function skipIntro() {
        if (videoEl && introEnd != null) {
            const target = Math.max(0, introEnd - 2);
            videoEl.currentTime = target;
            currentTime = target;
            sendSeek(target);
            autoPlayCount = 0;
            introSkipped = true;
        }
    }
    $effect(() => {
        if (autoSkipIntro && showSkipIntro) {
            skipIntro();
        }
    });

    function setLayoutMode(mode: 'auto' | 'mobile' | 'desktop') {
        layoutMode = mode;
        localStorage.setItem('player-layout-mode', mode);
    }
    function togglePanel(name: PanelName) {
        panel = panel === name ? null : name;
        resetControlsTimer();
        if (panel !== 'chat') return;
        unreadCount = 0;
        chatToasts = [];
        setTimeout(() => {
            chatScrollEl?.scrollTo(0, chatScrollEl.scrollHeight);
            chatInputEl?.focus({ preventScroll: true });
        }, MOTION.medium);
    }
    const closePanel = () => (panel = null);
    let showNextOverlay = $state(false);
    let nextEpisodeDismissed = $state(false);
    let nextCountdown = $state(5);
    let nextCountdownTimer: ReturnType<typeof setInterval>;
    let srcSwitching = false;
    let autoPlayCount = 0;
    let showStillWatching = $state(false);
    let stillWatchingTimeout: ReturnType<typeof setTimeout>;
    let progressInterval: ReturnType<typeof setInterval>;
    let resizeHandler: () => void;
    let orientationHandler: () => void;
    let iosViewportTimers: ReturnType<typeof setTimeout>[] = [];
    let viewportMeta: HTMLMetaElement | null = null;
    let viewportContent = '';
    let prankKnockActive = false;
    let prankKnockTimer: ReturnType<typeof setTimeout> | null = null;
    let prankAudioCtx: AudioContext | null = null;
    let prankKnockBuffer: AudioBuffer | null = null;

    async function initPrankKnock() {
        try {
            const me = await (await fetch('/api/auth/me', { credentials: 'include' })).json();
            if (!me?.prank_knock) return;
            prankKnockActive = true;
            const Ctx = window.AudioContext || (window as any).webkitAudioContext;
            prankAudioCtx = new Ctx();
            const resp = await fetch('/knock.mp3');
            const bytes = await resp.arrayBuffer();
            prankKnockBuffer = await prankAudioCtx.decodeAudioData(bytes);
            scheduleNextKnock();
        } catch {}
    }

    function scheduleNextKnock() {
        if (!prankKnockActive) return;
        const ms = 20000 + Math.random() * 60000;
        prankKnockTimer = setTimeout(() => {
            playKnock();
            scheduleNextKnock();
        }, ms);
    }

    function playKnock() {
        if (!prankAudioCtx || !prankKnockBuffer) return;
        try {
            const src = prankAudioCtx.createBufferSource();
            src.buffer = prankKnockBuffer;
            const panner = prankAudioCtx.createStereoPanner();
            panner.pan.value = Math.random() * 2 - 1;
            const gain = prankAudioCtx.createGain();
            gain.gain.value = 0.8;
            src.connect(panner).connect(gain).connect(prankAudioCtx.destination);
            src.start();
        } catch {}
    }
    let prevHtmlOverflow = '';
    let prevBodyOverflow = '';
    let prevHtmlGutter = '';

    function syncViewportSize() {
        windowWidth = window.innerWidth;
        windowHeight = window.innerHeight;
    }

    function resetIOSViewport() {
        if (!viewportMeta) return;
        viewportMeta.content = 'width=device-width, initial-scale=1, maximum-scale=1, viewport-fit=cover';
        window.scrollTo(0, 0);
        requestAnimationFrame(() => {
            if (!viewportMeta) return;
            syncViewportSize();
            requestAnimationFrame(() => {
                if (!viewportMeta) return;
                viewportMeta.content = viewportContent;
                syncViewportSize();
                window.scrollTo(0, 0);
            });
        });
    }

    function settleIOSViewport() {
        if (!isIPhone) return;
        for (const timer of iosViewportTimers) clearTimeout(timer);
        resetIOSViewport();
        iosViewportTimers = [setTimeout(resetIOSViewport, 180), setTimeout(resetIOSViewport, 650)];
    }

    onMount(() => {
        learn.ensureStatus();
        prevHtmlOverflow = document.documentElement.style.overflow;
        prevBodyOverflow = document.body.style.overflow;
        prevHtmlGutter = document.documentElement.style.scrollbarGutter;
        document.documentElement.style.overflow = 'hidden';
        document.body.style.overflow = 'hidden';
        document.documentElement.style.scrollbarGutter = 'auto';
        viewportMeta = document.querySelector('meta[name="viewport"]');
        viewportContent = viewportMeta?.content ?? '';
        const savedVol = localStorage.getItem('player-volume');
        const savedMuted = localStorage.getItem('player-muted');
        if (savedVol) volume = parseFloat(savedVol);
        if (savedMuted) muted = savedMuted === 'true';

        initPrankKnock();
        if ('mediaSession' in navigator) {
            navigator.mediaSession.setActionHandler('play', () => {
                if (videoEl) {
                    videoEl.play();
                    playing = true;
                }
            });
            navigator.mediaSession.setActionHandler('pause', () => {
                if (videoEl) {
                    videoEl.pause();
                    playing = false;
                }
            });
            navigator.mediaSession.setActionHandler('seekbackward', () => skip(-skipDuration));
            navigator.mediaSession.setActionHandler('seekforward', () => skip(skipDuration));
            navigator.mediaSession.playbackState = 'playing';
        }
        progressInterval = setInterval(() => {
            if (videoEl && onProgress && duration > 0) {
                onProgress(videoEl.currentTime, duration);
            }
        }, 10000);
        document.addEventListener('fullscreenchange', onFullscreenChange);
        document.addEventListener('webkitfullscreenchange', onFullscreenChange);
        document.addEventListener('visibilitychange', onVisibilityChange);
        if (isIPhone && videoEl) {
            videoEl.addEventListener('webkitbeginfullscreen', () => {
                isFullscreen = true;
                const t = currentSubTrack();
                if (t) t.mode = 'showing';
            });
            videoEl.addEventListener('webkitendfullscreen', () => {
                isFullscreen = false;
                const t = currentSubTrack();
                if (t) t.mode = 'hidden';
                settleIOSViewport();
            });
        }
        resizeHandler = syncViewportSize;
        orientationHandler = () => {
            if (!isFullscreen) settleIOSViewport();
        };
        window.addEventListener('resize', resizeHandler);
        window.addEventListener('orientationchange', orientationHandler);
        if (typeof window !== 'undefined' && window.visualViewport) {
            const vv = window.visualViewport;
            const onVv = () => {
                kbOffset = Math.max(0, window.innerHeight - vv.height - vv.offsetTop);
            };
            vv.addEventListener('resize', onVv);
            vv.addEventListener('scroll', onVv);
        }
        const savedFit = localStorage.getItem('player-fit');
        if (savedFit) videoFit = savedFit as typeof videoFit;
        setOnChatMessage((msg) => {
            unreadCount++;
            if (showChat) {
                setTimeout(() => chatScrollEl?.scrollTo(0, chatScrollEl.scrollHeight), 50);
            }
            if (isMobile) return;
            if (showChat) return;
            chatToasts = [...chatToasts.slice(-2), msg];
            setTimeout(() => {
                chatToasts = chatToasts.filter((t) => t !== msg);
            }, 5000);
        });
        setRemoteCallbacks({
            onPlay(time: number) {
                if (!videoEl) return;
                if (Math.abs(videoEl.currentTime - time) > 1) videoEl.currentTime = time;
                videoEl.play();
                playing = true;
            },
            onPause(time: number) {
                if (!videoEl) return;
                videoEl.currentTime = time;
                currentTime = time;
                videoEl.pause();
                playing = false;
            },
            onSeek(time: number) {
                if (!videoEl) return;
                videoEl.currentTime = time;
                currentTime = time;
            }
        });
        loadStream();
    });
    let watchTickTimer: ReturnType<typeof setInterval> | null = null;
    const WATCH_TICK_SECONDS = 15;

    function startWatchTicks() {
        if (watchTickTimer) return;
        watchTickTimer = setInterval(() => {
            if (!videoEl || videoEl.paused || videoEl.ended) return;
            if (document.visibilityState === 'hidden') return;
            const owner = showMediaId || mediaId;
            if (!owner || !Number.isFinite(videoEl.duration) || videoEl.duration <= 0) return;
            fetch('/api/watch/tick', {
                method: 'POST',
                credentials: 'include',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                    media_id: owner,
                    position: videoEl.currentTime,
                    duration: videoEl.duration
                })
            }).catch(() => {});
        }, WATCH_TICK_SECONDS * 1000);
    }

    function stopWatchTicks() {
        if (!watchTickTimer) return;
        clearInterval(watchTickTimer);
        watchTickTimer = null;
    }

    $effect(() => {
        if (playing) startWatchTicks();
        else stopWatchTicks();
    });

    onDestroy(() => {
        document.documentElement.style.overflow = prevHtmlOverflow;
        document.body.style.overflow = prevBodyOverflow;
        document.documentElement.style.scrollbarGutter = prevHtmlGutter;

        teardownHls();
        dub?.pause();
        evenSound?.close();
        stopWatchTicks();
        clearInterval(progressInterval);
        clearInterval(nextCountdownTimer);
        clearTimeout(controlsTimer);
        clearTimeout(stillWatchingTimeout);
        prankKnockActive = false;
        if (prankKnockTimer) clearTimeout(prankKnockTimer);
        if (prankAudioCtx) {
            prankAudioCtx.close();
            prankAudioCtx = null;
        }
        document.removeEventListener('fullscreenchange', onFullscreenChange);
        document.removeEventListener('webkitfullscreenchange', onFullscreenChange);
        document.removeEventListener('visibilitychange', onVisibilityChange);
        try {
            (screen.orientation as any)?.unlock?.();
        } catch {}
        if (resizeHandler) window.removeEventListener('resize', resizeHandler);
        if (orientationHandler) window.removeEventListener('orientationchange', orientationHandler);
        for (const timer of iosViewportTimers) clearTimeout(timer);
        if (viewportMeta) viewportMeta.content = viewportContent;
        viewportMeta = null;
        if (videoEl && onProgress && duration > 0) {
            onProgress(videoEl.currentTime, duration);
        }
        leaveSession();
    });
    let hls: Hls | null = null;
    function teardownHls() {
        hls?.destroy();
        hls = null;
    }
    function isHls(u: string) {
        return u.includes('.m3u8') || u.startsWith('/api/live/hls/');
    }

    let dub: HTMLAudioElement | null = null;

    const evenSoundWorks = canEvenSound();
    let evenSoundOn = $state(evenSoundWorks && localStorage.getItem(PLAYER_KEYS.evenSound) === 'true');
    let evenSound: EvenSound | null = null;

    $effect(() => {
        if (!videoEl || (!evenSoundOn && !evenSound)) return;
        evenSound ??= new EvenSound(() => sound(volume));
        evenSound.on = evenSoundOn;
        evenSound.take(videoEl);
        if (dub) evenSound.take(dub);
    });

    function toggleEvenSound() {
        keep(PLAYER_KEYS.evenSound, (evenSoundOn = !evenSoundOn));
    }

    function sound(v: number) {
        if (evenSound) evenSound.volume = v;
        const direct = (el: HTMLMediaElement) => (evenSound?.has(el) ? 1 : v);
        if (videoEl) {
            videoEl.volume = direct(videoEl);
            videoEl.muted = muted || !!dub;
        }
        if (dub) {
            dub.volume = direct(dub);
            dub.muted = muted;
        }
    }

    function setDub(index: number) {
        if (dub) {
            dub.pause();
            dub.removeAttribute('src');
            dub.load();
            evenSound?.drop(dub);
            dub = null;
        }
        const v = videoEl;
        if (index > 0 && v && src.startsWith('/api/stream/')) {
            const a = new Audio(`${src.split('?')[0]}/audio/${index}`);
            a.preload = 'auto';
            a.playbackRate = v.playbackRate;
            a.addEventListener('loadedmetadata', () => (a.currentTime = v.currentTime), { once: true });
            dub = a;
            evenSound?.take(a);
            if (!v.paused) a.play().catch(() => {});
        }
        sound(volume);
    }

    $effect(() => {
        const v = videoEl;
        if (!v) return;
        const follow = () => {
            const a = dub;
            if (!a || a.readyState < 1) return;
            if (Math.abs(a.currentTime - v.currentTime) > 0.3) a.currentTime = v.currentTime;
            if (a.playbackRate !== v.playbackRate) a.playbackRate = v.playbackRate;
            if (v.paused || v.readyState < 3) {
                if (!a.paused) a.pause();
            } else if (a.paused) a.play().catch(() => {});
        };
        const evs = ['play', 'playing', 'pause', 'waiting', 'seeked', 'ratechange', 'timeupdate'];
        for (const e of evs) v.addEventListener(e, follow);
        return () => {
            for (const e of evs) v.removeEventListener(e, follow);
        };
    });

    function syncRate(r: number) {
        const v = videoEl;
        if (!v || holdSpeedActive || Math.abs(v.playbackRate - r) < 0.001) return;
        v.playbackRate = r;
    }

    function syncStep() {
        const v = videoEl;
        if (!v || srcSwitching || v.ended) return;
        const e = expectedPosition();
        if (!e || (duration > 0 && e.time > duration - 0.5)) return;
        if (!e.playing) {
            syncRate(1);
            if (!v.paused) v.pause();
            if (!v.seeking && Math.abs(v.currentTime - e.time) > 0.3) v.currentTime = e.time;
            return;
        }
        if (v.paused) {
            if (v.readyState < 2 || v.seeking) return;
            if (Math.abs(v.currentTime - e.time) > 0.3) v.currentTime = e.time;
            v.play().catch(() => {});
            return;
        }
        if (v.seeking || v.readyState < 3) return;
        const d = e.time - v.currentTime;
        if (Math.abs(d) > 3) {
            v.currentTime = e.time;
            syncRate(1);
        } else if (Math.abs(d) < (v.playbackRate === 1 ? 0.25 : 0.05)) {
            syncRate(1);
        } else {
            syncRate(Math.round((1 + Math.max(-0.1, Math.min(0.1, d * 0.2))) * 100) / 100);
        }
    }

    const partyOn = $derived($watchTogether.active);
    $effect(() => {
        if (!partyOn) return;
        const id = setInterval(syncStep, 250);
        return () => {
            clearInterval(id);
            syncRate(1);
        };
    });

    let bufTimer: ReturnType<typeof setTimeout> | undefined;
    let bufSent = false;

    /** Called whenever a picture may be ready again. */
    /** 0 when playing, or when the place was changed during the break. */
    let pausedAt = 0;

    function backAfterBreak() {
        const long = pausedAt > 0 && Date.now() - pausedAt >= BREAK.afterMs;
        pausedAt = 0;
        if (long && videoEl && !live && !partyOn) videoEl.currentTime = afterBreak(videoEl.currentTime);
    }

    function pictureReady() {
        if (!videoEl || videoEl.seeking || videoEl.readyState < HTMLMediaElement.HAVE_FUTURE_DATA) return;
        waiting = false;
        opening = false;
    }

    function stallStart() {
        if (!partyOn || bufTimer) return;
        bufTimer = setTimeout(() => {
            bufTimer = undefined;
            if (videoEl && videoEl.readyState < 3 && !bufSent) {
                bufSent = true;
                sendBuffering(true);
            }
        }, 500);
    }

    function stallEnd() {
        clearTimeout(bufTimer);
        bufTimer = undefined;
        if (bufSent) {
            bufSent = false;
            sendBuffering(false);
        }
    }

    async function loadStream() {
        if (!videoEl) return;
        teardownHls();
        waiting = true;
        opening = true;
        selectedAudioIndex = 0;
        setDub(0);
        if (isHls(src)) {
            void attachHls(videoEl, src);
            srcSwitching = false;
            return;
        }
        const frag = resumePosition > 0 ? `#t=${Math.floor(resumePosition)}` : '';
        videoEl.src = src + frag;
        srcSwitching = false;

        const idx = await pickInitialAudioIndex();
        if (idx > 0 && videoEl) {
            selectedAudioIndex = idx;
            setDub(idx);
        }
    }

    function pickLevel(i: number) {
        if (!hls) return;
        hls.currentLevel = i;
        activeLevel = i;
    }

    function jumpToLive() {
        if (!live || !videoEl) return;
        const el = videoEl;
        const edge = hls?.liveSyncPosition ?? (el.seekable.length ? el.seekable.end(el.seekable.length - 1) : NaN);
        if (Number.isFinite(edge) && edge - el.currentTime > 2) el.currentTime = edge;
    }

    function playNative(el: HTMLVideoElement, url: string) {
        el.src = url;
        el.play().catch(() => {});
    }

    async function attachHls(el: HTMLVideoElement, url: string) {
        // iPhones without media source support play these streams themselves
        if (!('MediaSource' in window) && !('ManagedMediaSource' in window)) return playNative(el, url);
        let Hls;
        try {
            Hls = (await loadHls()).default;
        } catch (e) {
            console.error('[player] stream library could not be loaded', e);
            onStreamError?.();
            return;
        }
        // The player was closed or the source changed during the download
        if (videoEl !== el || src !== url) return;
        if (!Hls.isSupported()) return playNative(el, url);
        const { Events, ErrorTypes } = Hls;
        const h = new Hls({
            lowLatencyMode: false,
            liveSyncDurationCount: 2,
            manifestLoadingTimeOut: 15000,
            fragLoadingMaxRetry: 6,
            levelLoadingMaxRetry: 6,
            manifestLoadingMaxRetry: 4
        });
        hls = h;
        levels = [];
        activeLevel = -1;
        h.on(Events.MANIFEST_PARSED, () => {
            levels = h.levels.map((l, i) => ({
                i,
                label: l.height ? `${l.height}p` : `${Math.round((l.bitrate ?? 0) / 1000)}k`,
                meta: l.bitrate ? `${(l.bitrate / 1e6).toFixed(1)} Mbps` : ''
            }));
        });
        h.on(Events.LEVEL_SWITCHED, (_, d) => {
            activeLevel = h.autoLevelEnabled ? -1 : d.level;
        });
        let netRetries = 0;
        let backoff: ReturnType<typeof setTimeout> | null = null;
        h.on(Events.FRAG_BUFFERED, () => {
            netRetries = 0;
        });
        h.on(Events.ERROR, (_, data) => {
            if (!data.fatal) return;
            console.warn('[player] fatal hls error', data.type, data.details);
            if (data.type === ErrorTypes.NETWORK_ERROR) {
                if (++netRetries > 6) {
                    onStreamError?.();
                    return;
                }
                if (backoff) clearTimeout(backoff);
                backoff = setTimeout(() => h.startLoad(), Math.min(800 * netRetries, 4000));
            } else if (data.type === ErrorTypes.MEDIA_ERROR) h.recoverMediaError();
            else onStreamError?.();
        });
        h.loadSource(url);
        h.attachMedia(el);
        el.play().catch(() => {});
    }

    async function pickInitialAudioIndex(): Promise<number> {
        if (!mediaId) return 0;
        const showKey = showMediaId || mediaId;
        const saved = localStorage.getItem(`audio-lang-${showKey}`) || localStorage.getItem('player-audio-lang');
        if (!saved) return 0;
        try {
            const tracks = await api.audioTracks(mediaId);
            if (tracks.length <= 1) return 0;
            const idx = tracks.findIndex((t) => t.language === saved);
            return idx >= 0 ? idx : 0;
        } catch {
            return 0;
        }
    }
    function onLoadedData() {
        duration = videoEl?.duration || 0;
        if (resumePosition > 0 && videoEl) {
            videoEl.currentTime = resumePosition;
        }
        if (videoEl) {
            currentTime = videoEl.currentTime;
            sound(volume);
            loadAudioTracks();
            if (!$watchTogether.active) {
                videoEl
                    .play()
                    .then(() => {
                        playing = true;
                        autoFullscreenMobile();
                        resetControlsTimer();
                    })
                    .catch(() => {});
            }
            applyDefaultSubSelection();
        }
    }

    let didAutoSelectSubs = $state(false);

    function applyDefaultSubSelection() {
        if (didAutoSelectSubs) return;
        if (subtitles.length === 0 && !localStorage.getItem('player-sub-label')) return;
        const savedLabel = localStorage.getItem('player-sub-label');
        if (savedLabel === '__off__') {
            selectedSubIndex = -1;
            didAutoSelectSubs = true;
            return;
        }
        if (subtitles.length === 0) return;
        if (savedLabel) {
            const idx = subtitles.findIndex((s) => s.label === savedLabel);
            if (idx >= 0) {
                selectSubtitle(idx);
                didAutoSelectSubs = true;
                return;
            }
        }
        const engIdx = subtitles.findIndex(
            (s) => s.language.toLowerCase().startsWith('en') || s.label.toLowerCase() === 'english'
        );
        selectSubtitle(engIdx >= 0 ? engIdx : 0);
        didAutoSelectSubs = true;
    }

    $effect(() => {
        if (subtitles.length > 0 && videoEl) applyDefaultSubSelection();
    });

    $effect(() => {
        src;
        didAutoSelectSubs = false;
        didRestoreSecond = false;
    });

    let didRestoreSecond = false;
    $effect(() => {
        if (!didAutoSelectSubs || didRestoreSecond || subtitles.length === 0 || !videoEl) return;
        didRestoreSecond = true;
        const label = localStorage.getItem('player-sub2-label');
        if (!label || label === '__off__') return;
        untrack(() => {
            const idx = subtitles.findIndex((s) => s.label === label);
            if (idx >= 0 && idx !== selectedSubIndex) selectSecondSubtitle(idx);
        });
    });

    $effect(() => {
        subCacheBust;
        const i = untrack(() => secondSubIndex);
        if (i < 0) return;
        tick().then(() => {
            const track = currentSubTrack(i);
            if (track && i === secondSubIndex) {
                track.mode = 'hidden';
                track.oncuechange = updateSecondCues;
            }
        });
    });

    function onTimeUpdate() {
        if (!seeking && videoEl) {
            currentTime = videoEl.currentTime;
            endReplay();
            const lastChanceThreshold = creditsStart != null ? 10 : 15;
            if (
                autoNextEpisode &&
                onNextEpisode &&
                nextEpisode() &&
                duration > 0 &&
                duration - currentTime < lastChanceThreshold &&
                !showNextOverlay &&
                !nextEpisodeDismissed
            ) {
                triggerNextEpisode();
            }
        }
        updateBuffered();
    }

    function onVideoEnded() {
        playing = false;
        waiting = false;
        tapCount = 0;
        tapSide = null;
        clearTimeout(singleTapTimer);
        clearTimeout(holdSpeedTimer);
        showControlsNow();
        if (isIPhone && useNativeIOSFs && isFullscreen) exitFullscreen();
        if (onNextEpisode && nextEpisode()) {
            triggerNextEpisode();
        }
    }

    function updateBuffered() {
        if (videoEl && videoEl.buffered.length > 0) {
            buffered = videoEl.buffered.end(videoEl.buffered.length - 1);
        }
    }
    let hasAutoFsOnce = $state(false);

    function togglePlay() {
        if (!videoEl) return;
        autoPlayCount = 0;
        if (playing) {
            videoEl.pause();
            if (!isMobile) flashIcon('pause');
            sendPause(videoEl.currentTime);
        } else {
            videoEl.play();
            if (isIPhone && useNativeIOSFs && !hasAutoFsOnce && !isFullscreen) {
                hasAutoFsOnce = true;
                (videoEl as any)?.webkitEnterFullscreen?.();
                isFullscreen = true;
            }
            if (!isMobile) flashIcon('play');
            sendPlay(videoEl.currentTime);
        }
        playing = !playing;
        resetControlsTimer();
    }

    function flashIcon(type: 'play' | 'pause') {
        showPlayFlash = type;
        setTimeout(() => {
            showPlayFlash = null;
        }, 350);
    }

    function skip(seconds: number) {
        if (!videoEl) return;
        videoEl.currentTime = Math.max(0, Math.min(duration, videoEl.currentTime + seconds));
        currentTime = videoEl.currentTime;
        sendSeek(currentTime);
        resetControlsTimer();
    }

    function setVideoFit(fit: typeof videoFit) {
        videoFit = fit;
        localStorage.setItem('player-fit', fit);
        resetControlsTimer();
    }

    let fitNote = $state<'contain' | 'cover' | null>(null);
    let fitting = false;
    let fitNoteTimer: ReturnType<typeof setTimeout> | undefined;

    /** Not saved: the next film starts with the setting. */
    async function pinchFit(fit: 'contain' | 'cover') {
        const el = videoEl;
        if (!el || fitting || videoFit === fit) return;
        fitting = true;
        fitNote = fit;
        clearTimeout(fitNoteTimer);
        fitNoteTimer = setTimeout(() => (fitNote = null), VOLUME_NOTE_MS);
        const across = el.clientWidth / el.videoWidth;
        const down = el.clientHeight / el.videoHeight;
        const cover = Math.max(across, down) / Math.min(across, down);
        // The whole picture is scaled both ways, a cropped one would have cut edges
        const steps = fit === 'cover' ? [1, cover] : [cover, 1];
        const smooth = videoFit !== 'fill' && Number.isFinite(cover);
        videoFit = 'contain';
        await tick();
        if (smooth) {
            const move = el.animate(
                { scale: steps.map(String) },
                { duration: MOTION.medium, easing: 'ease-out', fill: 'forwards' }
            );
            await move.finished.catch(() => {});
            videoFit = fit;
            await tick();
            move.cancel();
        }
        videoFit = fit;
        fitting = false;
    }

    async function startWatchTogether() {
        try {
            const actualMediaId = showMediaId || mediaId;
            const episodeId = showMediaId ? mediaId : undefined;
            const { code } = await api.createParty(actualMediaId, episodeId);
            shareCode = code;
            showShareModal = true;
            const hostName = (localStorage.getItem('party-name') || 'Host').trim() || 'Host';
            joinSession(code, hostName, true, videoEl?.currentTime ?? 0);
        } catch (e) {
            tellError(e, t('player.party_failed'));
        }
    }

    function enterClipMode() {
        clipMode = true;
        clipStart = currentTime;
        clipEnd = Math.min(duration, currentTime + 15);
        clipSubsOn = true;
        clipUrl = '';
        clipFailed = false;
        if (videoEl) videoEl.pause();
        playing = false;
    }

    function exitClipMode() {
        clipMode = false;
    }

    async function createClip() {
        if (clipEnd <= clipStart) return;
        clipCreating = true;
        clipFailed = false;
        const track = clipSubsOn ? currentSubTrack() : null;
        try {
            const result = await api.createClip({
                media_id: showMediaId || mediaId,
                episode_id: currentEpisodeId || null,
                start: clipStart,
                end: clipEnd,
                subtitle_id: (track && subtitles[selectedSubIndex]?.id) ?? null,
                subtitle_shift: (track && cueShifts.get(track)) ?? 0,
                audio_track: selectedAudioIndex
            });
            clipUrl = `${window.location.origin}${result.url}.mp4`;
        } catch (e) {
            console.error('[clip] create failed:', e);
            clipFailed = true;
        } finally {
            clipCreating = false;
        }
    }

    function handleSendChat() {
        if (!chatInput.trim()) return;
        sendChat(chatInput);
        chatInput = '';
    }

    function onSubFileSelect(e: Event) {
        const input = e.target as HTMLInputElement;
        const file = input.files?.[0];
        if (!file) return;
        subUploadFile = file;
        const name = file.name.replace(/\.[^.]+$/, '');
        subUploadLabel = name;
    }

    async function doSubUpload() {
        if (!subUploadFile || !mediaId) return;
        subUploading = true;
        try {
            const newSub = await api.uploadSubtitle(mediaId, subUploadFile, subUploadLang, subUploadLabel);
            subtitles = [...subtitles, newSub];
            subCacheBust++;
            await new Promise((r) => setTimeout(r, 100));
            selectSubtitle(subtitles.length - 1);
            subUploadFile = null;
            subUploadLabel = '';
        } catch (e) {
            tellError(e, t('player.sub_upload_failed'));
        } finally {
            subUploading = false;
        }
    }

    async function deleteSubtitle(subId: string, index: number) {
        try {
            await api.deleteSubtitle(mediaId, subId);
            subtitles = subtitles.filter((s) => s.id !== subId);
            if (secondSubIndex === index) {
                selectSecondSubtitle(index);
            } else if (secondSubIndex > index) secondSubIndex--;
            if (selectedSubIndex === index) {
                selectSubtitle(-1);
                subCacheBust++;
            } else if (selectedSubIndex > index) selectedSubIndex--;
        } catch (e) {
            tellError(e, t('player.sub_delete_failed'));
        }
    }

    async function runSync(subId: string) {
        if (syncing) return;
        syncing = subId;
        syncErr = null;
        const wasSelected = selectedSubIndex >= 0 && subtitles[selectedSubIndex]?.id === subId;
        try {
            if (syncMethod === 'alass') await api.syncSubtitleAlass(subId);
            else if (syncMethod === 'whisper') await api.syncSubtitleWhisper(subId);
            else await api.syncSubtitle(subId);
            subCacheBust++;
            if (wasSelected) {
                await new Promise((r) => setTimeout(r, 200));
                const idx = subtitles.findIndex((s) => s.id === subId);
                if (idx >= 0) selectSubtitle(idx);
            }
        } catch (e: any) {
            console.error('[subs] sync failed:', e);
            syncErr = e?.message || String(e);
        } finally {
            syncing = null;
        }
    }

    async function searchSubDL() {
        if (!mediaId) return;
        subSearching = true;
        subSearchResults = [];
        try {
            subSearchResults = await api.searchSubtitles(mediaId, subSearchLang, releaseName);
        } catch (e) {
            console.error('[subs] subdl search failed:', e);
        } finally {
            subSearching = false;
            subSearched = true;
        }
    }

    async function downloadSubResult(result: import('#lib/types.ts').SubSearchResult) {
        if (!mediaId) return;
        subDownloading = result.url;
        subJobLabel = t('player.job.fetch');
        const stageTimer = setTimeout(() => {
            subJobLabel = t('player.job.sync');
        }, 2500);
        try {
            const lang = result.language.toLowerCase();
            const label = `${englishName(iso1Of(lang) ?? lang)}${result.source ? ` (${result.source})` : ''}`;
            const newSub = await api.downloadSubtitle(mediaId, result.url, lang, label);
            subtitles = [...subtitles, newSub];
            subCacheBust++;
            subSearchMode = false;
            subSearchResults = [];
            await new Promise((r) => setTimeout(r, 100));
            selectSubtitle(subtitles.length - 1);
        } catch (e) {
            tellError(e, t('player.sub_download_failed'));
        } finally {
            clearTimeout(stageTimer);
            subDownloading = null;
            subJobLabel = null;
        }
    }

    function setVolume(v: number) {
        volume = Math.max(0, Math.min(1, v));
        muted = volume === 0;
        sound(volume);
        localStorage.setItem('player-volume', String(volume));
        localStorage.setItem('player-muted', String(muted));
    }

    function noteVolume() {
        volumeNote = !showVolume;
        clearTimeout(volumeNoteTimer);
        volumeNoteTimer = setTimeout(() => (volumeNote = false), VOLUME_NOTE_MS);
    }

    function onVolumeClick(e: MouseEvent) {
        if (!volumeBarEl) return;
        const rect = volumeBarEl.getBoundingClientRect();
        setVolume((e.clientX - rect.left) / rect.width);
    }

    function onVolumeDragStart(e: MouseEvent) {
        volumeDragging = true;
        onVolumeClick(e);
        window.addEventListener('mousemove', onVolumeDragMove);
        window.addEventListener('mouseup', onVolumeDragEnd);
    }

    function onVolumeDragMove(e: MouseEvent) {
        if (volumeDragging) onVolumeClick(e);
    }

    function onVolumeDragEnd() {
        volumeDragging = false;
        showVolume = !!volumeBarEl?.closest('.volume')?.matches(':hover');
        window.removeEventListener('mousemove', onVolumeDragMove);
        window.removeEventListener('mouseup', onVolumeDragEnd);
    }

    function onVolumeKeydown(e: KeyboardEvent) {
        const step = e.shiftKey ? 0.1 : 0.05;
        if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') setVolume(volume - step);
        else if (e.key === 'ArrowRight' || e.key === 'ArrowUp') setVolume(volume + step);
        else if (e.key === 'Home') setVolume(0);
        else if (e.key === 'End') setVolume(1);
        else return;
        e.preventDefault();
        e.stopPropagation();
    }

    function toggleMute() {
        muted = !muted;
        sound(volume);
        localStorage.setItem('player-muted', String(muted));
    }

    function toggleFullscreen() {
        if (!containerEl) return;
        if (isFullscreen) {
            exitFullscreen();
        } else {
            enterFullscreen();
        }
    }

    async function enterFullscreen() {
        if (isIPhone && !useNativeIOSFs) {
            isFullscreen = true;
            window.scrollTo(0, 1);
            return;
        }
        if (isIPhone && useNativeIOSFs && (videoEl as any)?.webkitEnterFullscreen) {
            (videoEl as any).webkitEnterFullscreen();
            isFullscreen = true;
            return;
        }
        if (containerEl?.requestFullscreen) {
            try {
                await containerEl.requestFullscreen();
            } catch {}
        } else if ((containerEl as any)?.webkitRequestFullscreen) {
            (containerEl as any).webkitRequestFullscreen();
        } else if ((videoEl as any)?.webkitEnterFullscreen) {
            (videoEl as any).webkitEnterFullscreen();
        }
        try {
            await (screen.orientation as any)?.lock?.('landscape');
        } catch {}
    }

    function exitFullscreen() {
        if (isIPhone && !useNativeIOSFs) {
            isFullscreen = false;
            return;
        }
        if (isIPhone && useNativeIOSFs && (videoEl as any)?.webkitExitFullscreen) {
            (videoEl as any).webkitExitFullscreen();
            isFullscreen = false;
            return;
        }
        if (document.fullscreenElement) {
            document.exitFullscreen().catch(() => {});
        } else if ((document as any).webkitFullscreenElement) {
            (document as any).webkitExitFullscreen();
        } else if ((videoEl as any)?.webkitExitFullscreen) {
            (videoEl as any).webkitExitFullscreen();
        }
        try {
            (screen.orientation as any)?.unlock?.();
        } catch {}
    }

    function onFullscreenChange() {
        if (isIPhone) return;
        isFullscreen = !!(document.fullscreenElement || (document as any).webkitFullscreenElement);
    }
    function autoFullscreenMobile() {
        if (!('ontouchend' in window)) return;
        setTimeout(() => enterFullscreen(), 100);
    }
    function resetControlsTimer() {
        controlsVisible = true;
        clearTimeout(controlsTimer);
        if (playing && !menuOpen && !showVolume) {
            controlsTimer = setTimeout(
                () => {
                    controlsVisible = false;
                },
                isMobile ? 3500 : 3000
            );
        }
    }

    function showControlsNow() {
        controlsVisible = true;
        controlsShownAt = Date.now();
        clearTimeout(controlsTimer);
    }

    function onContainerMouseMove(e: MouseEvent) {
        if ('ontouchend' in window) return;
        // no controls for small hand movements during a press or a hold
        if (!controlsVisible && (e.buttons > 0 || holdSpeedActive)) return;
        resetControlsTimer();
    }

    function onContainerMouseLeave() {
        if ('ontouchend' in window) return;
        if (playing) {
            controlsTimer = setTimeout(() => {
                controlsVisible = false;
            }, 1000);
        }
    }
    function onSeekBarMouseDown(e: MouseEvent) {
        if (live) return;
        seeking = true;
        updateSeekFromMouse(e);
        window.addEventListener('mousemove', onSeekBarMouseMove);
        window.addEventListener('mouseup', onSeekBarMouseUp);
    }

    function onSeekBarMouseMove(e: MouseEvent) {
        if (seeking) updateSeekFromMouse(e);
    }

    function onSeekBarMouseUp(e: MouseEvent) {
        if (seeking && videoEl) {
            updateSeekFromMouse(e);
            videoEl.currentTime = currentTime;
            sendSeek(currentTime);
            autoPlayCount = 0;
        }
        seeking = false;
        window.removeEventListener('mousemove', onSeekBarMouseMove);
        window.removeEventListener('mouseup', onSeekBarMouseUp);
    }

    function onSeekBarHover(e: MouseEvent) {
        if (live || !seekTrackEl || !seekBarEl || !controlsVisible) return;
        const trackRect = seekTrackEl.getBoundingClientRect();
        const ratio = Math.max(0, Math.min(1, (e.clientX - trackRect.left) / trackRect.width));
        seekPreviewTime = ratio * duration;
        seekHovering = true;
    }

    function onSeekBarLeave() {
        seekHovering = false;
    }

    function updateSeekFromMouse(e: MouseEvent) {
        if (!seekTrackEl) return;
        const rect = seekTrackEl.getBoundingClientRect();
        const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
        currentTime = ratio * duration;
    }
    function seekTo(time: number) {
        if (!videoEl || duration <= 0) return;
        currentTime = Math.max(0, Math.min(duration, time));
        videoEl.currentTime = currentTime;
        sendSeek(currentTime);
        autoPlayCount = 0;
    }
    function onSeekBarKeydown(e: KeyboardEvent) {
        const step = e.shiftKey ? 30 : 10;
        if (e.key === 'ArrowLeft') seekTo(currentTime - step);
        else if (e.key === 'ArrowRight') seekTo(currentTime + step);
        else if (e.key === 'Home') seekTo(0);
        else if (e.key === 'End') seekTo(duration);
        else return;
        e.preventDefault();
        e.stopPropagation();
    }
    function onSeekBarTouch(e: TouchEvent) {
        if (!seekTrackEl || !e.touches[0]) return;
        const rect = seekTrackEl.getBoundingClientRect();
        const ratio = Math.max(0, Math.min(1, (e.touches[0].clientX - rect.left) / rect.width));
        currentTime = ratio * duration;
        if (videoEl) {
            videoEl.currentTime = currentTime;
            sendSeek(currentTime);
        }
    }
    async function loadAudioTracks() {
        if (!mediaId || audioTracksLoaded) return;
        audioTracksLoaded = true;
        try {
            const tracks = await api.audioTracks(mediaId);
            if (tracks.length <= 1) {
                audioTracks = [];
                return;
            }
            audioTracks = tracks.map((t) => ({
                id: String(t.index),
                label: t.label,
                language: t.language,
                codec: t.codec
            }));
            const showKey = showMediaId || mediaId;
            const savedShowLang = localStorage.getItem(`audio-lang-${showKey}`);
            const savedGlobalLang = localStorage.getItem('player-audio-lang');
            const savedLang = savedShowLang || savedGlobalLang;
            if (savedLang) {
                const idx = audioTracks.findIndex((t) => t.language === savedLang);
                if (idx >= 0) selectedAudioIndex = idx;
            }
        } catch {
            audioTracks = [];
        }
    }

    function selectAudio(index: number) {
        if (index === selectedAudioIndex) return;
        selectedAudioIndex = index;
        const lang = audioTracks[index]?.language || '';
        localStorage.setItem('player-audio-lang', lang);
        const showKey = showMediaId || mediaId;
        if (showKey) localStorage.setItem(`audio-lang-${showKey}`, lang);
        setDub(index);
    }

    let activeCueLines = $state<string[]>([]);

    function currentSubTrack(index = selectedSubIndex): TextTrack | null {
        if (!videoEl || index < 0) return null;
        return videoEl.querySelectorAll('track')[index]?.track ?? null;
    }

    /** A word, with short forms joined by any apostrophe subtitles use (geht's, geht’s). */
    const WORD_RE = /\p{L}+(?:['\u2019\u02BC]\p{L}+)*/gu;

    function wrapWords(html: string): string {
        return html
            .split(/(<[^>]+>|&[#a-z0-9]+;)/i)
            .map((part, i) =>
                i % 2 === 1
                    ? part
                    : part.replace(WORD_RE, (w) => `<span class="w" data-w="${w.toLowerCase()}">${w}</span>`)
            )
            .join('');
    }

    function cueLinesOf(cues: TextTrackCueList | VTTCue[] | null | undefined): string[] {
        if (!cues || cues.length === 0) return [];
        const wrap = secondSubIndex >= 0 || learnOn;
        const items: string[] = [];
        for (let i = 0; i < cues.length; i++) {
            const cue = cues[i] as VTTCue;
            const lines = cue.text
                .split(/\r?\n/)
                .map((l) => l.trim())
                .filter((l) => l.length > 0)
                .map((l) => (wrap ? wrapWords(sanitizeCueLine(l)) : sanitizeCueLine(l)));
            if (lines.length === 0) continue;
            if (subBgJoin) {
                items.push(lines.join('<br>'));
            } else {
                for (const line of lines) items.push(line);
            }
        }
        return items;
    }

    function plainOf(cues: TextTrackCueList | VTTCue[] | null | undefined): string {
        if (!cues) return '';
        let out = '';
        for (let i = 0; i < cues.length; i++) out += ' ' + (cues[i] as VTTCue).text.replace(/<[^>]+>/g, '');
        return out.replace(/\s+/g, ' ').trim();
    }

    let mainPlain = $state('');
    let secondPlain = $state('');

    function updateActiveCues() {
        const cues = videoEl && selectedSubIndex >= 0 ? currentSubTrack()?.activeCues : null;
        activeCueLines = cueLinesOf(cues);
        mainPlain = plainOf(cues);
        updateSecondCues();
    }

    let secondSubIndex = $state(-1);
    let secondCueLines = $state<string[]>([]);
    let secondCuePoller: ReturnType<typeof setInterval>;

    function sameLine(aStart: number, aEnd: number, bStart: number, bEnd: number) {
        const overlap = Math.min(aEnd, bEnd) - Math.max(aStart, bStart);
        return overlap > 0 && overlap >= 0.5 * Math.min(aEnd - aStart, bEnd - bStart);
    }

    function updateSecondCues() {
        const second =
            videoEl && secondSubIndex >= 0 && secondSubIndex !== selectedSubIndex
                ? currentSubTrack(secondSubIndex)
                : null;
        if (!second?.cues) {
            secondCueLines = [];
            secondPlain = '';
            return;
        }
        const main = selectedSubIndex >= 0 ? currentSubTrack() : null;
        const active = main?.activeCues;
        let from = Infinity;
        let to = -Infinity;
        for (let i = 0; active && i < active.length; i++) {
            from = Math.min(from, active[i].startTime);
            to = Math.max(to, active[i].endTime);
        }
        const picked: VTTCue[] = [];
        if (to > from) {
            for (let i = 0; i < second.cues.length; i++) {
                const c = second.cues[i] as VTTCue;
                if (c.startTime >= to) break;
                if (sameLine(c.startTime, c.endTime, from, to)) picked.push(c);
            }
        } else if (second.activeCues) {
            for (let i = 0; i < second.activeCues.length; i++) {
                const c = second.activeCues[i] as VTTCue;
                let orphan = true;
                for (let j = 0; main?.cues && j < main.cues.length; j++) {
                    const m = main.cues[j];
                    if (m.startTime >= c.endTime) break;
                    if (sameLine(c.startTime, c.endTime, m.startTime, m.endTime)) {
                        orphan = false;
                        break;
                    }
                }
                if (orphan) picked.push(c);
            }
        }
        secondCueLines = cueLinesOf(picked);
        secondPlain = plainOf(picked);
    }

    /** languages the word aligner has vectors for */
    const ALIGN_LANGS = ['en', 'pl', 'de'];
    const alignCache = new Map<string, [string, string][]>();
    let alignPairs: [string, string][] = [];
    let subsEl = $state<HTMLDivElement | null>(null);

    $effect(() => {
        const a = mainPlain;
        const b = secondPlain;
        const la = subtitles[selectedSubIndex]?.language ?? '';
        const lb = subtitles[secondSubIndex]?.language ?? '';
        alignPairs = [];
        if (!a || !b || !ALIGN_LANGS.includes(iso1Of(la) ?? '') || !ALIGN_LANGS.includes(iso1Of(lb) ?? '')) return;
        const key = `${la}|${lb}|${a}|${b}`;
        const hit = alignCache.get(key);
        if (hit) {
            alignPairs = hit;
            return;
        }
        if (alignCache.size > 400) alignCache.clear();
        api.alignLines(la, lb, a, b)
            .then((r) => {
                alignCache.set(key, r.pairs);
                if (mainPlain === a && secondPlain === b) alignPairs = r.pairs;
            })
            .catch(() => alignCache.set(key, []));
    });

    function clearWordHl() {
        subsEl?.querySelectorAll('.is-hl').forEach((el) => el.classList.remove('is-hl'));
    }

    let ttsSeq = 0;

    function speakWord(word: string, lang: string) {
        if (typeof speechSynthesis === 'undefined') return;
        const bcp = bcp47Of(lang);
        const u = new SpeechSynthesisUtterance(word);
        u.lang = bcp;
        const voice = speechSynthesis
            .getVoices()
            .find((v) => v.lang.replace('_', '-').toLowerCase().startsWith(bcp.slice(0, 2).toLowerCase()));
        if (voice) u.voice = voice;
        u.rate = 0.9;
        const seq = ++ttsSeq;
        sound(volume * 0.25);
        u.onend = u.onerror = () => {
            if (seq === ttsSeq) sound(volume);
        };
        speechSynthesis.cancel();
        speechSynthesis.speak(u);
    }

    function onSubWord(e: Event) {
        clearWordHl();
        const el = (e.target as HTMLElement | null)?.closest?.('.w') as HTMLElement | null;
        if (!el || !subsEl) return;
        const w = el.dataset.w;
        const fromSecond = !!el.closest('.custom-sub-second');
        if (e.type === 'click' && learnOn && !fromSecond) {
            e.stopPropagation();
            openLearnWord(el.textContent ?? w ?? '');
        } else if (e.type === 'click') {
            e.stopPropagation();
            const lang = subtitles[fromSecond ? secondSubIndex : selectedSubIndex]?.language ?? '';
            if (w) speakWord(w, lang);
        }
        const partners = alignPairs.filter((p) => p[fromSecond ? 1 : 0] === w).map((p) => p[fromSecond ? 0 : 1]);
        if (partners.length === 0) return;
        el.classList.add('is-hl');
        subsEl.querySelectorAll<HTMLElement>('.w').forEach((span) => {
            if (!!span.closest('.custom-sub-second') !== fromSecond && partners.includes(span.dataset.w ?? '')) {
                span.classList.add('is-hl');
            }
        });
    }

    // ---- learning mode -------------------------------------------------------
    /** Seconds before a line ends at which auto-pause stops the video. */
    const AUTO_PAUSE_LEAD = 0.08;
    /** How often the auto-pause check runs while playing. */
    const AUTO_PAUSE_POLL_MS = 50;
    /** A line counts as started this many seconds before its cue begins. */
    const LINE_EPS = 0.05;

    const learnLang = $derived.by(() => {
        learn.status;
        return learn.learnable(subtitles[selectedSubIndex]?.language);
    });
    const learnAvailable = $derived.by(() => {
        learn.status;
        return subtitles.some((s) => learn.learnable(s.language));
    });
    const learnOn = $derived(learnMode && !!learnLang);
    /** language of the explanations: the second track's, else the interface's */
    const glossLang = $derived.by(() => {
        const second = secondSubIndex === selectedSubIndex ? null : iso1Of(subtitles[secondSubIndex]?.language);
        return second && UI_LANGS.includes(second) ? second : i18n.lang.toLowerCase();
    });
    let learnWord = $state<string | null>(null);
    let revealSecond = $state(false);
    let pauseAtEnd: number | null = null;

    function setLearnMode(on: boolean) {
        learnMode = on;
        learnWord = null;
        try {
            localStorage.setItem(LEARN_MODE_KEY, String(on));
        } catch {}
    }

    function setLearnAutoPause(on: boolean) {
        learnAutoPause = on;
        try {
            localStorage.setItem(LEARN_PAUSE_KEY, String(on));
        } catch {}
    }

    $effect(() => {
        if (learnLang && learnMode) learn.loadWords(learnLang);
    });

    // colour the words of the learned line by how well they are known
    $effect(() => {
        activeCueLines;
        learn.version;
        const lang = learnLang;
        if (!learnOn || !lang) return;
        tick().then(() => {
            if (!subsEl) return;
            const spans = [...subsEl.querySelectorAll<HTMLElement>('.w')].filter(
                (s) => !s.closest('.custom-sub-second')
            );
            // written as shown: German capitalises nouns, so case tells words apart
            const words = spans.map((s) => s.textContent ?? '');
            const missing = words.filter((w) => w && learn.lemmaOf(lang, w) === undefined);
            if (missing.length > 0) {
                learn.resolve(lang, missing);
                return;
            }
            for (const s of spans) s.dataset.s = learn.statusOf(lang, s.textContent ?? '');
        });
    });

    // a new line hides the translation again and sets where auto-pause stops
    $effect(() => {
        mainPlain;
        revealSecond = false;
        const cues = untrack(() => (videoEl && selectedSubIndex >= 0 ? currentSubTrack()?.activeCues : null));
        let end = -Infinity;
        for (let i = 0; cues && i < cues.length; i++) end = Math.max(end, cues[i].endTime);
        pauseAtEnd = end > 0 ? end : null;
    });

    $effect(() => {
        if (!learnOn || !learnAutoPause || !playing) return;
        const timer = setInterval(() => {
            if (!videoEl || pauseAtEnd == null || videoEl.paused) return;
            if (videoEl.currentTime >= pauseAtEnd - AUTO_PAUSE_LEAD) {
                pauseAtEnd = null;
                videoEl.pause();
                sendPause(videoEl.currentTime);
            }
        }, AUTO_PAUSE_POLL_MS);
        return () => clearInterval(timer);
    });

    function mainCues(): VTTCue[] {
        const cues = currentSubTrack()?.cues;
        return cues ? (Array.from(cues) as VTTCue[]) : [];
    }

    /** Jumps to the previous (-1), current (0) or next (1) line and plays it. */
    function gotoLine(dir: -1 | 0 | 1) {
        if (!videoEl) return;
        const cues = mainCues();
        if (cues.length === 0) return;
        const now = videoEl.currentTime;
        let cur = -1;
        for (let i = 0; i < cues.length && cues[i].startTime <= now + LINE_EPS; i++) cur = i;
        const target = Math.max(0, Math.min(cues.length - 1, dir === 0 ? cur : cur + dir));
        learnWord = null;
        seekTo(cues[target].startTime);
        if (videoEl.paused) videoEl.play();
    }

    function openLearnWord(word: string) {
        if (!word || !learnLang) return;
        learnWord = word;
        if (videoEl && !videoEl.paused) {
            videoEl.pause();
            sendPause(videoEl.currentTime);
        }
    }

    /** Start and end of the lines on screen. */
    function activeLineSpan(): [number, number] | null {
        const cues = selectedSubIndex >= 0 ? currentSubTrack()?.activeCues : null;
        let from = Infinity;
        let to = -Infinity;
        for (let i = 0; cues && i < cues.length; i++) {
            from = Math.min(from, cues[i].startTime);
            to = Math.max(to, cues[i].endTime);
        }
        return to > from ? [from, to] : null;
    }

    async function saveLearnCard(lemma: string, headword: string, meaning: string) {
        if (!learnLang || !learnWord) return;
        const span = activeLineSpan();
        await api.learnAddCard({
            lang: learnLang,
            lemma,
            headword,
            word: learnWord,
            sentence: mainPlain,
            translation: secondPlain || null,
            meaning: meaning || null,
            media_id: showMediaId || mediaId || null,
            episode_id: currentEpisodeId ?? null,
            start: span?.[0] ?? null,
            end: span?.[1] ?? null,
            audio_track: selectedAudioIndex
        });
    }

    function selectSecondSubtitle(index: number) {
        const prev = currentSubTrack(secondSubIndex);
        if (prev && secondSubIndex !== selectedSubIndex) {
            prev.mode = 'disabled';
            prev.oncuechange = null;
        }
        clearInterval(secondCuePoller);
        secondSubIndex = index === secondSubIndex || index === selectedSubIndex ? -1 : index;
        const track = currentSubTrack(secondSubIndex);
        if (track) {
            track.mode = 'hidden';
            track.oncuechange = updateSecondCues;
            let attempts = 0;
            const want = secondSubIndex;
            secondCuePoller = setInterval(() => {
                attempts++;
                if (currentSubTrack(want)?.cues?.length || attempts > 50) {
                    clearInterval(secondCuePoller);
                    updateSecondCues();
                }
            }, 100);
        }
        updateSecondCues();
        const label = secondSubIndex >= 0 ? subtitles[secondSubIndex]?.label : null;
        localStorage.setItem('player-sub2-label', label ?? '__off__');
    }

    function sanitizeCueLine(line: string): string {
        const escaped = line.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
        return escaped.replace(/&lt;(\/?)(i|b|u)&gt;/gi, '<$1$2>');
    }

    let cueLoadPoller: ReturnType<typeof setInterval>;

    function selectSubtitle(index: number) {
        showSubtitle(index);
        const label = subtitles[index]?.label;
        localStorage.setItem('player-sub-label', label ?? '__off__');
        if (label) keep(PLAYER_KEYS.lastSub, label);
        if (panel === 'subs') closePanel();
        resetControlsTimer();
    }

    function showSubtitle(index: number) {
        replayUntil = null;
        selectedSubIndex = index;
        if (index >= 0 && index === secondSubIndex) secondSubIndex = -1;
        clearInterval(cueLoadPoller);
        if (videoEl) {
            for (let i = 0; i < videoEl.textTracks.length; i++) {
                const track = videoEl.textTracks[i];
                track.mode = 'disabled';
                track.oncuechange = null;
            }
            const track = currentSubTrack(index);
            if (track) {
                track.mode = 'hidden';
                track.oncuechange = updateActiveCues;
            }
            const second = currentSubTrack(secondSubIndex);
            if (second) {
                second.mode = 'hidden';
                second.oncuechange = updateSecondCues;
            }
            updateActiveCues();
            if (index >= 0) {
                let attempts = 0;
                cueLoadPoller = setInterval(() => {
                    attempts++;
                    const t = currentSubTrack(index);
                    if (t?.cues && t.cues.length > 0) {
                        clearInterval(cueLoadPoller);
                        updateActiveCues();
                    } else if (attempts > 50) {
                        clearInterval(cueLoadPoller);
                    }
                }, 100);
            }
        }
    }
    function triggerNextEpisode() {
        if (showNextOverlay || srcSwitching) return;
        autoPlayCount++;
        if (autoPlayCount >= 5) {
            showStillWatching = true;
            clearTimeout(stillWatchingTimeout);
            stillWatchingTimeout = setTimeout(() => {
                if (showStillWatching) {
                    showStillWatching = false;
                    if (videoEl) {
                        videoEl.pause();
                        playing = false;
                    }
                    exitFullscreen();
                }
            }, 120000);
            return;
        }

        showNextOverlay = true;
        nextCountdown = 15;
        clearInterval(nextCountdownTimer);
        nextCountdownTimer = setInterval(() => {
            nextCountdown--;
            if (nextCountdown <= 0) {
                clearInterval(nextCountdownTimer);
                showNextOverlay = false;
                onNextEpisode?.();
            }
        }, 1000);
    }

    function cancelNextEpisode() {
        showNextOverlay = false;
        nextEpisodeDismissed = true;
        clearInterval(nextCountdownTimer);
    }

    function playNextNow() {
        showNextOverlay = false;
        clearInterval(nextCountdownTimer);
        onNextEpisode?.();
    }

    function stillWatchingContinue() {
        showStillWatching = false;
        clearTimeout(stillWatchingTimeout);
        autoPlayCount = 0;
        showNextOverlay = true;
        nextCountdown = 15;
        clearInterval(nextCountdownTimer);
        nextCountdownTimer = setInterval(() => {
            nextCountdown--;
            if (nextCountdown <= 0) {
                clearInterval(nextCountdownTimer);
                showNextOverlay = false;
                onNextEpisode?.();
            }
        }, 1000);
    }

    function stillWatchingStop() {
        showStillWatching = false;
        clearTimeout(stillWatchingTimeout);
        autoPlayCount = 0;
        if (videoEl) {
            videoEl.pause();
            playing = false;
        }
        exitFullscreen();
    }

    function resetSpaceHold() {
        spaceHeld = false;
        clearTimeout(holdSpeedTimer);
        if (holdSpeedActive) stopHoldSpeed();
    }

    function onVisibilityChange() {
        if (document.visibilityState === 'hidden') resetSpaceHold();
    }

    const KEY_RUNS: Record<PlayerAction, () => void> = {
        space: pressSpace,
        toggle: togglePlay,
        back: () => skip(-skipDuration),
        forward: () => skip(skipDuration),
        slower: () => adjustSpeed(-SPEED_KEY_STEP),
        faster: () => adjustSpeed(SPEED_KEY_STEP),
        frameBack: () => frameStep(false),
        frameForward: () => frameStep(true),
        louder: () => stepVolume(VOLUME_STEP),
        quieter: () => stepVolume(-VOLUME_STEP),
        mute: () => {
            toggleMute();
            noteVolume();
        },
        fullscreen: toggleFullscreen,
        glow: toggleGlow,
        help: () => togglePanel('help'),
        close: closeTop,
        subsLater: () => shiftSubtitles(SUB_DELAY.step),
        subsEarlier: () => shiftSubtitles(-SUB_DELAY.step),
        replay: replayWithSubtitles,
        linePrevious: () => gotoLine(-1),
        lineAgain: () => gotoLine(0),
        lineNext: () => gotoLine(1),
        translation: () => (revealSecond = !revealSecond)
    };
    /** Keys that work while the help is open. */
    const HELP_KEYS: PlayerAction[] = ['help', 'close'];

    function stepVolume(delta: number) {
        setVolume(volume + delta);
        noteVolume();
    }

    function toggleGlow() {
        keep(PLAYER_KEYS.glow, (glow = !glow));
        glowNote = true;
        volumeNote = false;
        clearTimeout(glowNoteTimer);
        glowNoteTimer = setTimeout(() => (glowNote = false), VOLUME_NOTE_MS);
    }

    /** Subtitles of foreign parts only. */
    const FORCED = /forced/i;
    /** Subtitles that were off are shown up to this second. */
    let replayUntil = $state<number | null>(null);

    function replayWithSubtitles() {
        if (!videoEl) return;
        const from = videoEl.currentTime;
        if (selectedSubIndex < 0) {
            const index = usualSubtitle();
            if (index >= 0) {
                showSubtitle(index);
                replayUntil = from;
            }
        }
        skip(-REPLAY.seconds);
        showSkipFlash('left', REPLAY.seconds);
        if (!playing) togglePlay();
    }

    /** The subtitles picked last, or the first ones in the language of the app, then in English. */
    function usualSubtitle(): number {
        const last = subtitles.findIndex((s) => s.label === localStorage.getItem(PLAYER_KEYS.lastSub));
        if (last >= 0) return last;
        for (const lang of [iso1Of(i18n.lang), 'en']) {
            const index = subtitles.findIndex((s) => iso1Of(s.language) === lang && !FORCED.test(s.label));
            if (index >= 0) return index;
        }
        return subtitles.length > 0 ? 0 : -1;
    }

    function endReplay() {
        if (replayUntil === null || !videoEl) return;
        const over = videoEl.currentTime - replayUntil;
        if (over < 0 || (over < REPLAY.tail && activeCueLines.length > 0)) return;
        showSubtitle(-1);
    }

    function pressSpace() {
        if (spaceHeld) return;
        spaceHeld = true;
        clearTimeout(holdSpeedTimer);
        clearTimeout(singleClickTimer);
        lastClickTime = 0;
        holdSpeedTimer = setTimeout(() => startHoldSpeed(), 500);
    }

    function closeTop() {
        if (learnWord) learnWord = null;
        else if (panel) closePanel();
        else if (isFullscreen) document.exitFullscreen?.();
    }

    function onKeydown(e: KeyboardEvent) {
        if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
        const bind = keyBind(e);
        if (!bind || (bind.learnOnly && !learnOn)) return;
        if (panel === 'help' && !HELP_KEYS.includes(bind.action)) return;
        if (bind.action !== 'close') e.preventDefault();
        if (bind.action === 'space') e.stopPropagation();
        KEY_RUNS[bind.action]();
    }

    function onKeyup(e: KeyboardEvent) {
        if (e.key === ' ' && panel !== 'help') {
            e.preventDefault();
            e.stopPropagation();
            if (!spaceHeld) return;
            spaceHeld = false;
            clearTimeout(holdSpeedTimer);
            if (holdSpeedActive) {
                stopHoldSpeed();
            } else {
                togglePlay();
            }
        }
    }
    let lastTapTime = 0;
    let tapCount = 0;
    let tapSide: 'left' | 'right' | null = null;
    let singleTapTimer: ReturnType<typeof setTimeout>;
    let controlsShownAt = 0;

    let skipFlash = $state<string | null>(null);
    let skipFlashSide = $state<'left' | 'right'>('right');
    let skipFlashTimer: ReturnType<typeof setTimeout>;
    let holdSpeedActive = $state(false);
    /** Controls hidden at the start of a hold stay hidden, with a short note instead of the pill. */
    let holdHidden = $state(false);
    /** The timeline without the buttons, for the rest of a longer hold. */
    const barOnly = $derived(holdSpeedActive && !holdHidden && !controlsVisible);
    let holdSpeedTimer: ReturnType<typeof setTimeout>;
    let savedPlaybackRate = 1;
    let holdSpeedUsed = false;
    let spaceHeld = false;
    let singleClickTimer: ReturnType<typeof setTimeout>;
    let lastClickTime = 0;
    /** Seconds the cues of a track were moved by hand, on top of the times in the file. */
    const cueShifts = new WeakMap<TextTrack, number>();

    function frameStep(forward: boolean) {
        if (!videoEl) return;
        if (!videoEl.paused) videoEl.pause();
        const step = 1 / 30;
        const target = videoEl.currentTime + (forward ? step : -step);
        videoEl.currentTime = Math.max(0, Math.min(duration || Infinity, target));
    }

    let subShiftFlash = $state<number | null>(null);
    let subShiftFlashTimer: ReturnType<typeof setTimeout>;

    function shiftSubtitles(delta: number) {
        if (!videoEl || selectedSubIndex < 0) return;
        const track = currentSubTrack();
        if (!track || !track.cues) return;
        for (let i = 0; i < track.cues.length; i++) {
            const cue = track.cues[i] as VTTCue;
            cue.startTime = Math.max(0, cue.startTime + delta);
            cue.endTime = Math.max(0, cue.endTime + delta);
        }
        cueShifts.set(track, (cueShifts.get(track) ?? 0) + delta);
        subSync = Math.round((subSync + delta) * 10) / 10;
        try {
            localStorage.setItem('player-sub-sync', String(subSync));
        } catch {}
        subShiftFlash = subSync;
        clearTimeout(subShiftFlashTimer);
        subShiftFlashTimer = setTimeout(() => {
            subShiftFlash = null;
        }, 1200);
        updateActiveCues();
    }

    function adjustSpeed(delta: number) {
        const next = Math.round((currentSpeed + delta) * 100) / 100;
        setSpeed(Math.max(SPEED.min, Math.min(SPEED.max, next)));
    }

    function startHoldSpeed() {
        if (!videoEl || holdSpeedActive) return;
        if (videoEl.paused) videoEl.play();
        savedPlaybackRate = currentSpeed;
        videoEl.playbackRate = HOLD_SPEED;
        holdHidden = !controlsVisible;
        if (controlsVisible && !menuOpen) {
            clearTimeout(controlsTimer);
            controlsTimer = setTimeout(() => (controlsVisible = false), HOLD_CONTROLS_MS);
        }
        holdSpeedActive = true;
        holdSpeedUsed = true;
    }

    function stopHoldSpeed() {
        if (!videoEl || !holdSpeedActive) return;
        videoEl.playbackRate = savedPlaybackRate;
        currentSpeed = savedPlaybackRate;
        holdSpeedActive = false;
        clearTimeout(holdSpeedTimer);
    }

    /** Distance of two fingers at the start, null without a pinch. */
    let pinchFrom: number | null = null;

    function fingerGap({ touches: [a, b] }: TouchEvent) {
        return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
    }

    function onContainerTouchMove(e: TouchEvent) {
        if (!pinchFrom || e.touches.length !== 2) return;
        const change = fingerGap(e) / pinchFrom;
        if (change > PINCH) void pinchFit('cover');
        else if (change < 1 / PINCH) void pinchFit('contain');
        else return;
        pinchFrom = fingerGap(e);
    }

    function onContainerTouchStart(e: TouchEvent) {
        const target = e.target as HTMLElement;
        if (target.closest('button, input, select, a')) return;
        if (menuOpen) return;
        if (showNextOverlay || videoEl?.ended) return;
        if (e.touches.length === 2 && !holdSpeedActive) {
            clearTimeout(holdSpeedTimer);
            clearTimeout(singleTapTimer);
            pinchFrom = fingerGap(e);
            return;
        }
        if (pinchFrom !== null) return;
        holdSpeedUsed = false;
        clearTimeout(holdSpeedTimer);
        holdSpeedTimer = setTimeout(() => startHoldSpeed(), 400);
    }

    function onVideoAreaMouseDown(e: MouseEvent) {
        if (e.button !== 0) return;
        if (spaceHeld) return;
        e.preventDefault();
        holdSpeedUsed = false;
        clearTimeout(holdSpeedTimer);
        holdSpeedTimer = setTimeout(() => startHoldSpeed(), 500);
        const onUp = () => {
            if (holdSpeedActive) {
                stopHoldSpeed();
                holdSpeedUsed = true;
            }
            clearTimeout(holdSpeedTimer);
            window.removeEventListener('mouseup', onUp);
        };
        window.addEventListener('mouseup', onUp);
    }

    function showSkipFlash(side: 'left' | 'right', total: number) {
        skipFlashSide = side;
        skipFlash = `${side === 'left' ? '−' : '+'}${total} s`;
        clearTimeout(skipFlashTimer);
        skipFlashTimer = setTimeout(() => {
            skipFlash = null;
        }, 800);
    }

    function onContainerTouchEnd(e: TouchEvent) {
        if (!('ontouchend' in window)) return;
        clearTimeout(holdSpeedTimer);
        if (pinchFrom !== null) {
            if (e.touches.length === 0) pinchFrom = null;
            return;
        }
        if (holdSpeedActive) {
            stopHoldSpeed();
            return;
        }
        const target = e.target as HTMLElement;
        if (target.closest('button, input, select, a')) return;
        if (menuOpen) return;
        if (showNextOverlay || videoEl?.ended) {
            showControlsNow();
            return;
        }

        const now = Date.now();
        const touch = e.changedTouches[0];
        if (!touch) return;

        const rect = containerEl?.getBoundingClientRect();
        const mid = rect ? rect.left + rect.width / 2 : 0;
        const side = touch.clientX < mid ? 'left' : 'right';

        if (now - lastTapTime < 400 && tapSide === side) {
            tapCount++;
            clearTimeout(singleTapTimer);
            if (side === 'left') skip(-skipDuration);
            else skip(skipDuration);
            showSkipFlash(side, tapCount * skipDuration);
            lastTapTime = now;
        } else if (now - lastTapTime < 400) {
            tapCount = 1;
            tapSide = side;
            clearTimeout(singleTapTimer);
            if (side === 'left') skip(-skipDuration);
            else skip(skipDuration);
            showSkipFlash(side, skipDuration);
            lastTapTime = now;
        } else {
            tapCount = 0;
            tapSide = side;
            lastTapTime = now;
            singleTapTimer = setTimeout(() => {
                if (tapCount === 0) {
                    if (controlsVisible && Date.now() - controlsShownAt > 3000) {
                        controlsVisible = false;
                        clearTimeout(controlsTimer);
                    } else if (!controlsVisible) {
                        controlsVisible = true;
                        controlsShownAt = Date.now();
                        resetControlsTimer();
                    }
                }
                tapCount = 0;
            }, 250);
        }
    }

    function onVideoAreaClick(e: MouseEvent) {
        if ('ontouchend' in window) return;
        if (spaceHeld) {
            e.preventDefault();
            return;
        }
        if (holdSpeedUsed) {
            holdSpeedUsed = false;
            return;
        }

        const now = Date.now();
        if (now - lastClickTime < 300) {
            clearTimeout(singleClickTimer);
            lastClickTime = 0;
            toggleFullscreen();
            return;
        }
        lastClickTime = now;
        singleClickTimer = setTimeout(() => {
            togglePlay();
            lastClickTime = 0;
        }, 300);
    }
    function onVideoAreaKeydown(e: KeyboardEvent) {
        if (e.key !== 'Enter') return;
        e.preventDefault();
        e.stopPropagation();
        togglePlay();
    }
    function onControlAreaClick(e: MouseEvent | TouchEvent) {
        e.stopPropagation();
    }

    function parseReleaseTags(name: string | null | undefined): string[] {
        if (!name) return [];
        const n = name.replace(/\./g, ' ');
        const tags: string[] = [];
        const seen = new Set<string>();
        const push = (t: string) => {
            const k = t.toLowerCase();
            if (seen.has(k)) return;
            seen.add(k);
            tags.push(t);
        };

        const res = n.match(/\b(2160p|1440p|1080p|720p|480p|4k|uhd)\b/i);
        if (res) push(res[1].toLowerCase() === 'uhd' ? '2160p' : res[1].toLowerCase());

        const platform = n.match(/\b(AMZN|NF|ATVP|HMAX|DSNP|PCOK|HULU|MAX|PMTP|iTunes|iT|APTV|CRAV|STAN|CR)\b/);
        if (platform) push(platform[1]);

        const src = n.match(/\b(WEB-?DL|WEBRip|BluRay|BDRip|BRRip|HDTV|HDRip|DVDRip|REMUX)\b/i);
        if (src) push(src[1].replace('WEBDL', 'WEB-DL'));

        const codec = n.match(/\b(x265|x264|HEVC|AV1|H[\s\.\-]?264|H[\s\.\-]?265)\b/i);
        if (codec) {
            const c = codec[1].toUpperCase().replace(/[\s\.\-]/g, '');
            push(c === 'H264' ? 'H.264' : c === 'H265' ? 'H.265' : c);
        }

        if (/\b(Atmos)\b/i.test(n)) push('Atmos');
        else {
            const audio = n.match(
                /\b(DDP?\s?\d[\s\.]?\d?|DTS(?:-HD)?(?:-MA)?|TrueHD|AAC2?[\s\.]?0?|AC-?3|FLAC|OPUS)\b/i
            );
            if (audio) push(audio[1].replace(/\s+/g, '.').toUpperCase());
        }

        if (/\bDoVi|Dolby[\s\.]Vision|\bDV\b/i.test(n)) push('DV');
        if (/\bHDR10\+/i.test(n)) push('HDR10+');
        else if (/\bHDR/i.test(n)) push('HDR');

        const group = n.match(/-([A-Za-z0-9]+)(?:\s*\[[^\]]+\])?\s*$/);
        if (group && group[1].length <= 12) push(group[1]);

        return tags;
    }

    const releaseTags = $derived(parseReleaseTags(releaseName));

    type Tool = {
        icon: IconName;
        label: string;
        run: () => void;
        panel?: PanelName;
        key?: PlayerAction;
        lit?: boolean;
        dot?: boolean;
    };
    const party = $derived($watchTogether.active);
    const following = $derived(onNextEpisode ? nextEpisode() : null);
    const tools = $derived<Tool[]>([
        ...(party ? [panelTool('chat', 'chat', 'player.chat', { dot: unreadCount > 0 && !showChat })] : []),
        ...(episodes.length > 0 ? [panelTool('episodes', 'episodes', 'player.episodes')] : []),
        panelTool('subs', 'subs', 'player.audio_and_subs', { lit: selectedSubIndex >= 0 }),
        ...(live ? [panelTool('source', 'cloud', 'live.quality')] : []),
        panelTool('settings', 'gear', 'player.settings'),
        {
            icon: isFullscreen ? 'shrink' : 'expand',
            label: t(isFullscreen ? 'player.fullscreen_exit' : 'reader.fullscreen'),
            run: toggleFullscreen,
            key: 'fullscreen'
        }
    ]);

    function panelTool(name: PanelName, icon: IconName, label: string, extra: Partial<Tool> = {}): Tool {
        return { icon, label: t(label), panel: name, run: () => togglePanel(name), ...extra };
    }

    const volumePercent = $derived(muted ? 0 : Math.round(volume * 100));
    const volumeIcon = $derived<IconName>(
        muted || volume === 0 ? 'volume-off' : volume < 0.5 ? 'volume-low' : 'volume-high'
    );

    let progressPct = $derived(live ? 100 : duration > 0 ? (currentTime / duration) * 100 : 0);
    let bufferedPct = $derived(live ? 100 : duration > 0 ? (buffered / duration) * 100 : 0);
    const smallPoster = $derived(posterUrl?.replace('/w500/', '/w185/'));
    let lastSrc = $state('');
    let seededSrc = $state(false);
    $effect(() => {
        if (!seededSrc) {
            lastSrc = src;
            seededSrc = true;
            return;
        }
        if (src !== lastSrc && videoEl) {
            lastSrc = src;
            srcSwitching = true;
            pausedAt = 0;
            replayUntil = null;
            showNextOverlay = false;
            nextEpisodeDismissed = false;
            introSkipped = false;
            audioTracksLoaded = false;
            selectedSubIndex = -1;
            secondSubIndex = -1;
            activeCueLines = [];
            secondCueLines = [];
            subCacheBust++;
            clearInterval(nextCountdownTimer);
            clearInterval(cueLoadPoller);
            clearInterval(secondCuePoller);
            for (let i = 0; i < videoEl.textTracks.length; i++) {
                videoEl.textTracks[i].mode = 'disabled';
                videoEl.textTracks[i].oncuechange = null;
            }
            loadStream();
        }
    });
    $effect(() => {
        if (menuOpen) {
            controlsVisible = true;
            clearTimeout(controlsTimer);
        }
    });
    $effect(() => {
        subBgJoin;
        updateActiveCues();
    });
</script>

<svelte:window onkeydown={onKeydown} onkeyup={onKeyup} onblur={resetSpaceHold} />
<input type="file" accept=".srt,.vtt,.ass,.ssa" class="hidden" bind:this={subFileInput} onchange={onSubFileSelect} />

<div
    bind:this={containerEl}
    role="application"
    aria-label={episodeLabel ?? title}
    class="pw-pl-root fixed inset-0 z-(--pw-z-screen) bg-black overflow-hidden select-none group/player {isMobile
        ? 'compact'
        : ''} {controlsVisible ? '' : 'cursor-none'}"
    style="height: 100dvh;"
    onmousemove={onContainerMouseMove}
    onmouseleave={onContainerMouseLeave}
    ontouchstart={onContainerTouchStart}
    ontouchmove={onContainerTouchMove}
    ontouchend={onContainerTouchEnd}
    ontouchcancel={() => (pinchFrom = null)}
>
    {#if glow && videoEl && !isMobile && videoFit === 'contain' && !prefersReducedMotion.current}
        <PlayerGlow video={videoEl} />
    {/if}
    <video
        bind:this={videoEl}
        crossorigin="anonymous"
        playsinline
        controlslist="nodownload nofullscreen noremoteplayback"
        disableremoteplayback
        class="w-full h-full sub-{subSize} sub-color-{subColor} sub-bg-{subBg} sub-bgc-{subBgColor} sub-bgo-{subBgOpacity} {controlsVisible
            ? 'subs-up'
            : ''}"
        style="object-fit: {videoFit}; --sub-y: {subYOffset}px; pointer-events: none;"
        preload="auto"
        onloadeddata={onLoadedData}
        ontimeupdate={onTimeUpdate}
        onended={onVideoEnded}
        onplay={() => {
            playing = true;
            backAfterBreak();
            jumpToLive();
        }}
        onpause={() => {
            playing = false;
            pausedAt = Date.now();
        }}
        onwaiting={() => {
            waiting = true;
            stallStart();
        }}
        oncanplay={() => {
            pictureReady();
            stallEnd();
        }}
        onplaying={() => {
            pictureReady();
            stallEnd();
        }}
        onseeking={() => {
            waiting = true;
            pausedAt = 0;
        }}
        onseeked={pictureReady}
        onsuspend={() => {
            // no loading before the first tap on some phones
            if (videoEl?.paused) waiting = false;
        }}
        onerror={() => (waiting = false)}
    >
        {#key subCacheBust}
            {#each subtitles as sub, i (sub.media_id + ':' + sub.id)}
                <track
                    kind="subtitles"
                    src="{subUrlBuilder ? subUrlBuilder(sub) : api.subtitleUrl(sub.media_id, sub.id)}?v={subCacheBust}"
                    srclang={sub.language}
                    label={sub.label}
                />
            {/each}
        {/key}
    </video>
    {#if partyOn && $watchTogether.wait && $watchTogether.waiting.length > 0}
        <p class="note">{t('player.waiting_for', { names: $watchTogether.waiting.join(', ') })}</p>
    {/if}
    {#if opening && smallPoster && !live}<PlayerOpening poster={smallPoster} />{/if}
    {#if waiting}<PlayerRing bare={isMobile && controlsVisible} />{/if}
    {#if skipFlash}<p class="skipped at-{skipFlashSide}">{skipFlash}</p>{/if}
    {#if holdSpeedActive && holdHidden && !controlsVisible}
        <p class="note brief">{fmtSpeed(HOLD_SPEED)}<Icon name="skip-fast" solid class="w-4 h-4" /></p>
    {/if}
    {#if volumeNote}
        <p class="note"><Icon name={volumeIcon} class="w-4 h-4" />{volumePercent}%</p>
    {/if}
    {#if fitNote}
        <p class="note">{t(FIT_CHOICES.find((c) => c.value === fitNote)!.label)}</p>
    {/if}
    {#if glowNote}
        <p class="note">{t(glow ? 'player.glow_on' : 'player.glow_off')}</p>
    {/if}
    {#if showPlayFlash}
        <span class="flash" aria-hidden="true"><Icon name={showPlayFlash} class="w-10 h-10" /></span>
    {/if}
    {#if showSkipIntro}
        <CueBar><CueButton icon="skip-fast" label={t('player.skip_intro')} onClick={skipIntro} /></CueBar>
    {/if}
    <div
        class="absolute inset-0 z-[5]"
        role="button"
        tabindex="-1"
        aria-label={t('player.toggle')}
        data-area
        onclick={onVideoAreaClick}
        onkeydown={onVideoAreaKeydown}
        onmousedown={onVideoAreaMouseDown}
    ></div>
    {#if activeCueLines.length > 0 || secondCueLines.length > 0}
        <!-- svelte-ignore a11y_mouse_events_have_key_events -->
        <div
            bind:this={subsEl}
            role="presentation"
            onmouseover={onSubWord}
            onmouseout={clearWordHl}
            onclick={onSubWord}
            class="custom-subs sub-{subSize} sub-color-{subColor} sub-bg-{subBg} sub-bgc-{subBgColor} sub-bgo-{subBgOpacity} {controlsVisible ||
            barOnly
                ? 'subs-up'
                : ''}"
        >
            {#if learnWord && learnLang}
                <LearnWord
                    lang={learnLang}
                    gloss={glossLang}
                    word={learnWord}
                    {isMobile}
                    onSpeak={(w) => speakWord(w, learnLang ?? '')}
                    onSave={saveLearnCard}
                    onClose={() => (learnWord = null)}
                />
            {/if}
            {#if secondCueLines.length > 0}
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <div
                    class="custom-sub-second"
                    class:is-blurred={learnOn && !revealSecond}
                    role="presentation"
                    onclick={(e) => {
                        if (learnOn && !revealSecond) {
                            e.stopPropagation();
                            revealSecond = true;
                        }
                    }}
                >
                    {#each secondCueLines as line}
                        <div class="custom-sub-line">{@html line}</div>
                    {/each}
                </div>
            {/if}
            {#each activeCueLines as line}
                <div class="custom-sub-line">{@html line}</div>
            {/each}
        </div>
    {/if}
    <div class="controls" class:off={!controlsVisible && !barOnly} class:bar-only={barOnly}>
        <header>
            {#if onBack}
                <button class="ctl" onclick={onBack} aria-label={t('common.back')} title={t('common.back')}>
                    <Icon name="chevron-left" class="w-6 h-6" strokeWidth={2} />
                </button>
            {/if}
            {#if smallPoster}<img src={smallPoster} alt="" decoding="async" />{/if}
            <div class="what">
                <h1>{episodeLabel ?? title}</h1>
                {#if releaseTags.length > 0}<p>{releaseTags.join(' · ')}</p>{/if}
            </div>
            {#if party}
                <span class="people" title={plural('player.watching', $watchTogether.participants)}>
                    <i></i>{$watchTogether.participants}
                </span>
            {/if}
        </header>
        <!-- The fade above the controls lets the mouse through to the subtitles under it -->
        <footer>
            <div
                bind:this={seekBarEl}
                class="seek"
                role="slider"
                aria-label={t('player.seek')}
                aria-valuemin="0"
                aria-valuemax={Math.max(0, Math.floor(duration))}
                aria-valuenow={Math.max(0, Math.floor(currentTime))}
                aria-valuetext={live ? t('player.live') : `${fmtClock(currentTime)} / ${fmtClock(duration)}`}
                tabindex="0"
                onmousedown={onSeekBarMouseDown}
                onmousemove={onSeekBarHover}
                onmouseleave={onSeekBarLeave}
                ontouchstart={onSeekBarTouch}
                ontouchmove={onSeekBarTouch}
                onkeydown={onSeekBarKeydown}
            >
                <div bind:this={seekTrackEl} class="track" class:held={holdSpeedActive && !live}>
                    <i class="buffered" style:width="{bufferedPct}%"></i>
                    <i class="played" style:width="{progressPct}%"></i>
                    {#if holdSpeedActive && !holdHidden && !live}<HoldPill speed={HOLD_SPEED} at={progressPct} />{/if}
                    {#if seekHovering && !holdSpeedActive && duration > 0}
                        <span class="peek" style:left="{(seekPreviewTime / duration) * 100}%"
                            >{fmtClock(seekPreviewTime)}</span
                        >
                    {/if}
                </div>
            </div>
            <div class="bar">
                <button class="ctl big wide" onclick={togglePlay} aria-label={t('player.toggle')}>
                    <Icon name={playing ? 'pause' : 'play'} class="w-7 h-7" />
                </button>
                {#if following}
                    <button
                        class="ctl wide"
                        onclick={playNextNow}
                        aria-label={t('player.next_episode')}
                        title={t('player.next_episode')}
                    >
                        <Icon name="next-track" class="w-6 h-6" />
                    </button>
                {/if}
                <div
                    class="volume wide"
                    class:open={showVolume}
                    role="group"
                    aria-label={t('player.volume')}
                    onmouseenter={() => (showVolume = true)}
                    onmouseleave={() => {
                        if (!volumeDragging) showVolume = false;
                    }}
                >
                    <button
                        class="ctl"
                        onclick={toggleMute}
                        title={withKey(t('player.mute'), 'mute')}
                        aria-label={t('player.mute')}
                        aria-pressed={muted}
                    >
                        <Icon name={volumeIcon} class="w-6 h-6" />
                    </button>
                    <div
                        class="level"
                        role="slider"
                        aria-label={t('player.volume')}
                        aria-valuemin="0"
                        aria-valuemax="100"
                        aria-valuenow={volumePercent}
                        tabindex="0"
                        onfocus={() => (showVolume = true)}
                        onblur={() => (showVolume = false)}
                        onmousedown={onVolumeDragStart}
                        onclick={onVolumeClick}
                        onkeydown={onVolumeKeydown}
                    >
                        <div bind:this={volumeBarEl} class="track">
                            <i class="played" style:width="{volumePercent}%"></i>
                        </div>
                        <span class="percent" aria-hidden="true">{volumePercent}%</span>
                    </div>
                </div>
                {#if live}
                    <span class="time live"><i></i>{t('player.live')}</span>
                {:else}
                    <PlayTime current={currentTime} {duration} speed={currentSpeed} spread={isMobile} />
                {/if}
                <div class="tools">
                    {#if following}
                        <button class="ctl slim" onclick={playNextNow}>
                            <Icon name="next-track" class="w-6 h-6" />
                            <span>{t('player.next')}</span>
                        </button>
                    {/if}
                    {#each tools as tool (tool.icon)}
                        <button
                            class="ctl"
                            class:lit={tool.lit}
                            onclick={tool.run}
                            title={tool.key ? withKey(tool.label, tool.key) : tool.label}
                            aria-label={tool.label}
                            aria-expanded={tool.panel ? panel === tool.panel : undefined}
                        >
                            <Icon name={tool.icon} class="w-6 h-6" />
                            <span>{tool.label}</span>
                            {#if tool.dot}<i></i>{/if}
                        </button>
                    {/each}
                </div>
            </div>
        </footer>
    </div>
    {#if controlsVisible}
        <button class="middle" onclick={togglePlay} aria-label={t('player.toggle')}>
            <Icon name={playing ? 'pause' : 'play'} class="w-12 h-12" />
        </button>
    {/if}
    {#if panel === 'subs'}
        <AudioSubsPanel
            {isMobile}
            {audioTracks}
            {selectedAudioIndex}
            {selectedSubIndex}
            {secondSubIndex}
            {subtitles}
            {partyMode}
            evenSound={evenSoundWorks ? evenSoundOn : null}
            onEvenSound={toggleEvenSound}
            {learnAvailable}
            learnReady={!!learnLang}
            {learnMode}
            {learnAutoPause}
            onLearnMode={setLearnMode}
            onLearnAutoPause={setLearnAutoPause}
            {syncErr}
            {syncing}
            bind:subSearchMode
            bind:subSearchLang
            bind:subSearchResults
            {subSearching}
            bind:subSearched
            {subDownloading}
            bind:subUploadFile
            bind:subUploadLabel
            bind:subUploadLang
            {subUploading}
            {aiTranslating}
            {aiTranslateErr}
            onClose={closePanel}
            onSelectAudio={selectAudio}
            onSelectSubtitle={selectSubtitle}
            onSelectSecondSubtitle={selectSecondSubtitle}
            onRunSync={runSync}
            onDeleteSubtitle={deleteSubtitle}
            onSearch={searchSubDL}
            onDownload={downloadSubResult}
            onAiTranslate={runAiTranslate}
            onUpload={doSubUpload}
            onOpenFile={() => subFileInput?.click()}
        />
    {:else if panel === 'source'}
        <LiveSourcePanel
            {isMobile}
            sourceName={sourceName || t('live.source')}
            {sourceMirrors}
            {levels}
            {activeLevel}
            onPickLevel={pickLevel}
            onReconnect={() => onStreamError?.()}
            onClose={closePanel}
        />
    {:else if panel === 'settings'}
        <PlayerSettingsPanel
            {isMobile}
            {isIPhone}
            partyActive={party}
            {unreadCount}
            {currentSpeed}
            bind:skipDuration
            bind:autoNextEpisode
            bind:autoSkipIntro
            bind:useNativeIOSFs
            {layoutMode}
            {videoFit}
            bind:subSize
            bind:subColor
            bind:subBg
            bind:subBgColor
            bind:subBgOpacity
            bind:subBgJoin
            bind:subSync
            bind:subYOffset
            onClose={closePanel}
            onHelp={() => togglePanel('help')}
            onClip={enterClipMode}
            onOpenChat={() => togglePanel('chat')}
            onStartParty={startWatchTogether}
            onLeaveParty={leaveSession}
            onSetSpeed={setSpeed}
            onSetVideoFit={setVideoFit}
            onSetLayoutMode={setLayoutMode}
        />
    {:else if panel === 'help'}
        <PlayerHelp skipSeconds={skipDuration} {learnOn} onClose={closePanel} />
    {:else if panel === 'episodes'}
        <EpisodeDrawer
            {episodes}
            {currentEpisodeId}
            {currentSeason}
            {currentEpisodeNum}
            {tmdbEpisodes}
            {tmdbId}
            {episodeProgress}
            {isMobile}
            onClose={closePanel}
            onSelect={(ep) => onEpisodeSelect?.(ep)}
        />
    {/if}
    {#if showStillWatching}
        <div class="still" role="dialog" aria-label={t('player.still_watching')}>
            <h2>{t('player.still_watching')}</h2>
            <p>{t('player.pausing_in_2min')}</p>
            <div>
                <!-- svelte-ignore a11y_autofocus -->
                <button class="pw-btn is-go" autofocus onclick={stillWatchingContinue}>{t('player.continue')}</button>
                <button class="pw-btn" onclick={stillWatchingStop}>{t('player.stop')}</button>
            </div>
        </div>
    {:else if showNextOverlay && nextEpisode()}
        <NextEpisodeOverlay
            episode={nextEpisode()!}
            countdown={nextCountdown}
            onPlayNow={playNextNow}
            onCancel={cancelNextEpisode}
        />
    {:else if showCreditsOverlay}
        <CreditsOverlay
            hasNext={creditsHasNext}
            onSkipCredits={skipCredits}
            onNextEpisode={creditsNextEpisode}
            onDismiss={() => (creditsDismissed = true)}
        />
    {/if}
    {#if clipMode}
        <ClipPanel
            bind:clipStart
            bind:clipEnd
            bind:subsOn={clipSubsOn}
            subsLabel={subtitles[selectedSubIndex]?.label ?? ''}
            {clipUrl}
            {currentTime}
            {duration}
            {clipCreating}
            failed={clipFailed}
            onExit={exitClipMode}
            onCreate={createClip}
        />
    {/if}
    {#if subJobLabel}<p class="note" role="status"><Ring size={16} />{subJobLabel}</p>{/if}
    {#if subShiftFlash !== null}
        <p class="note" role="status">{t('player.sync_offset')} <b>{fmtDelay(subShiftFlash)}</b></p>
    {/if}
    <WatchTogetherPanel
        {isMobile}
        quiet={!controlsVisible && panel === null}
        {kbOffset}
        {showChat}
        bind:chatInput
        {chatToasts}
        {shareCode}
        bind:showShareModal
        bind:chatScrollEl
        bind:chatInputEl
        onToggleChat={() => togglePanel('chat')}
        onSendChat={handleSendChat}
    />
</div>

<style>
    .controls {
        position: absolute;
        z-index: 20;
        inset: 0;
        display: flex;
        flex-direction: column;
        justify-content: space-between;
        color: #fff;
        pointer-events: none;
        transition:
            opacity var(--pw-medium),
            visibility var(--pw-medium);
    }
    .off {
        visibility: hidden;
        opacity: 0;
    }
    header,
    .seek,
    .bar {
        pointer-events: auto;
    }
    header,
    .bar,
    footer::before {
        transition:
            opacity var(--pw-medium),
            visibility var(--pw-medium);
    }
    .bar-only :is(header, .bar),
    .bar-only footer::before {
        visibility: hidden;
        opacity: 0;
    }
    header {
        display: flex;
        align-items: center;
        gap: 14px;
        padding: calc(18px + env(safe-area-inset-top)) 32px 64px 20px;
        background: linear-gradient(rgb(0 0 0 / 0.78), transparent);
    }
    header img {
        width: 40px;
        aspect-ratio: 2 / 3;
        border-radius: 5px;
        object-fit: cover;
    }
    .what {
        flex: 1;
        min-width: 0;
    }
    h1 {
        margin: 0;
        overflow: hidden;
        font-size: 17px;
        font-weight: 600;
        letter-spacing: -0.01em;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .what p {
        margin: 2px 0 0;
        overflow: hidden;
        color: rgb(255 255 255 / 0.66);
        font-size: 13px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .people {
        display: flex;
        align-items: center;
        gap: 7px;
        height: 30px;
        padding: 0 11px;
        border-radius: 99px;
        background: rgb(16 18 20 / 0.6);
        font-size: 14px;
        font-weight: 600;
    }
    .people i,
    .live i {
        width: 8px;
        height: 8px;
        border-radius: 50%;
        background: var(--pw-ok);
        animation: pw-pulse 2s ease-in-out infinite;
    }
    .live i {
        background: var(--pw-live);
    }
    footer {
        --side: 32px;
        /* Room for the pill beside the timeline, 8px short of the screen edge */
        --edge: calc(var(--side) - 8px);
        position: relative;
        padding: 72px var(--side) calc(16px + env(safe-area-inset-bottom));
    }
    footer::before {
        position: absolute;
        z-index: -1;
        inset: 0;
        background: linear-gradient(transparent, rgb(0 0 0 / 0.82));
        content: '';
    }
    .seek {
        position: relative;
        display: flex;
        align-items: center;
        height: 24px;
        outline: 0;
        cursor: pointer;
    }
    .track {
        position: relative;
        width: 100%;
        height: 4px;
        border-radius: 99px;
        background: rgb(255 255 255 / 0.22);
        transition: height var(--pw-fast);
    }
    .seek:is(:hover, :focus-visible) .track,
    .track.held {
        height: 7px;
    }
    .track i {
        position: absolute;
        inset: 0 auto 0 0;
        border-radius: 99px;
    }
    .buffered {
        background: rgb(255 255 255 / 0.28);
    }
    .played {
        background: var(--pw-accent);
    }
    .played::after {
        position: absolute;
        top: 50%;
        right: 0;
        width: 14px;
        height: 14px;
        border-radius: 50%;
        background: #fff;
        content: '';
        scale: 0;
        translate: 50% -50%;
        transition: scale var(--pw-fast);
    }
    :is(.seek, .level):is(:hover, :focus-visible) .played::after,
    .compact .played::after {
        scale: 1;
    }
    .peek {
        position: absolute;
        bottom: 18px;
        padding: 4px 10px;
        border-radius: 7px;
        background: var(--pw-bg);
        font-size: 13px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
        translate: -50% 0;
    }
    .bar {
        display: flex;
        align-items: center;
        gap: 4px;
        margin: 4px -10px 0;
    }
    .ctl {
        position: relative;
        display: grid;
        flex: none;
        min-width: 46px;
        height: 46px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 10px;
        background: none;
        color: rgb(255 255 255 / 0.88);
        cursor: pointer;
        transition:
            background var(--pw-fast),
            scale var(--pw-fast) var(--pw-ease);
    }
    .ctl:hover {
        background: rgb(255 255 255 / 0.12);
        color: #fff;
    }
    .ctl:active {
        scale: 0.94;
    }
    :is(.ctl, .middle, .seek, .level):focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .lit,
    .ctl[aria-expanded='true'] {
        color: var(--pw-accent);
    }
    .ctl[aria-expanded='true'] {
        background: var(--pw-active);
    }
    .ctl i {
        position: absolute;
        top: 8px;
        right: 8px;
        width: 9px;
        height: 9px;
        border-radius: 50%;
        background: var(--pw-ok);
    }
    .volume {
        display: flex;
        align-items: center;
    }
    .level {
        display: flex;
        align-items: center;
        width: 0;
        height: 46px;
        overflow: hidden;
        outline: 0;
        opacity: 0;
        cursor: pointer;
        transition:
            width var(--pw-medium) var(--pw-ease),
            opacity var(--pw-medium),
            padding var(--pw-medium);
    }
    .open .level {
        width: 156px;
        padding: 0 10px 0 6px;
        opacity: 1;
    }
    .percent {
        flex: none;
        width: 48px;
        font-size: 13.5px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
        text-align: right;
    }
    .time {
        padding: 0 10px;
        font-size: 14.5px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
    .live {
        display: flex;
        align-items: center;
        gap: 8px;
    }
    .tools {
        display: flex;
        flex: 1;
        justify-content: flex-end;
        gap: 4px;
    }
    .ctl span,
    .slim,
    .middle {
        display: none;
    }

    /* Phone layout: play in the middle, tools with names under the timeline */
    .compact header {
        gap: 10px;
        padding: calc(8px + env(safe-area-inset-top)) 12px 32px 6px;
    }
    .compact header img {
        width: 26px;
        border-radius: 4px;
    }
    .compact h1 {
        font-size: 14.5px;
    }
    .compact .what p {
        font-size: 12px;
    }
    .compact footer {
        --side: 16px;
        padding-block: 28px calc(6px + env(safe-area-inset-bottom));
    }
    .compact .wide {
        display: none;
    }
    .compact .bar {
        flex-wrap: wrap;
        margin: 0;
    }
    .compact .time {
        flex: 1 0 100%;
        padding: 0;
        font-size: 13px;
    }
    .compact .tools {
        justify-content: space-between;
        gap: 0;
    }
    .compact .tools .ctl {
        flex: 1 1 0;
        gap: 3px;
        min-width: 0;
        height: 54px;
        align-content: center;
    }
    .compact .ctl span {
        display: block;
        max-width: 100%;
        overflow: hidden;
        font-size: 12px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .compact .middle {
        position: absolute;
        z-index: 22;
        top: 50%;
        left: 50%;
        display: grid;
        width: 76px;
        height: 76px;
        place-items: center;
        border: 0;
        border-radius: 50%;
        background: rgb(16 18 20 / 0.5);
        color: #fff;
        cursor: pointer;
        translate: -50% -50%;
    }

    /* Short messages over the picture */
    .note {
        position: absolute;
        z-index: 30;
        top: calc(24px + env(safe-area-inset-top));
        left: 50%;
        display: flex;
        align-items: center;
        gap: 9px;
        max-width: calc(100% - 32px);
        margin: 0;
        padding: 8px 15px;
        border-radius: 99px;
        background: rgb(16 18 20 / 0.82);
        color: #fff;
        font-size: 14px;
        pointer-events: none;
        translate: -50% 0;
        animation: pw-fade-up var(--pw-medium) var(--pw-ease);
    }
    .note b {
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
    .brief {
        animation: brief 1.4s var(--pw-ease) forwards;
    }
    @keyframes brief {
        0%,
        100% {
            opacity: 0;
        }
        12%,
        75% {
            opacity: 1;
        }
    }
    .skipped {
        position: absolute;
        z-index: 10;
        top: 50%;
        margin: 0;
        padding: 10px 20px;
        border-radius: 99px;
        background: rgb(16 18 20 / 0.7);
        color: #fff;
        font-size: 18px;
        font-weight: 600;
        pointer-events: none;
        translate: 0 -50%;
    }
    .at-left {
        left: 12%;
    }
    .at-right {
        right: 12%;
    }
    .flash {
        position: absolute;
        z-index: 10;
        top: 50%;
        left: 50%;
        display: grid;
        width: 84px;
        height: 84px;
        margin: -42px 0 0 -42px;
        place-items: center;
        border-radius: 50%;
        background: rgb(16 18 20 / 0.55);
        color: #fff;
        pointer-events: none;
        animation: flash 0.4s ease-out forwards;
    }
    @keyframes flash {
        to {
            opacity: 0;
            scale: 1.5;
        }
    }
    .still {
        position: absolute;
        z-index: 55;
        inset: 0;
        display: grid;
        align-content: center;
        justify-items: center;
        gap: 8px;
        padding: 24px;
        background: rgb(8 9 10 / 0.88);
        color: var(--pw-fg);
        text-align: center;
    }
    .still h2 {
        margin: 0;
        font-size: 30px;
        font-weight: 650;
        letter-spacing: -0.02em;
    }
    .still p {
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 15px;
    }
    .still div {
        display: flex;
        gap: 8px;
        margin-top: 16px;
    }

    video::-webkit-media-controls,
    video::-webkit-media-controls-enclosure,
    video::-webkit-media-controls-overlay-play-button,
    video::-webkit-media-controls-start-playback-button,
    video::-webkit-media-controls-play-button {
        display: none !important;
        -webkit-appearance: none !important;
        opacity: 0 !important;
    }

    video::cue {
        font-family: 'Segoe UI', 'Helvetica Neue', Arial, sans-serif;
        color: white;
        background: transparent;
        text-shadow:
            2px 2px 1px rgba(0, 0, 0, 1),
            -2px -2px 1px rgba(0, 0, 0, 1),
            2px -2px 1px rgba(0, 0, 0, 1),
            -2px 2px 1px rgba(0, 0, 0, 1),
            0px 0px 4px rgba(0, 0, 0, 0.8),
            0px 2px 6px rgba(0, 0, 0, 0.5);
        line-height: 1.3;
        font-weight: 700;
    }
    .custom-subs {
        position: absolute;
        left: 0;
        right: 0;
        bottom: 5%;
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 3px;
        pointer-events: none;
        z-index: 10;
        padding: 0 6%;
        text-align: center;
        transition: bottom 0.3s ease;
    }
    .custom-subs.subs-up {
        bottom: calc(5% + 66px);
    }
    /* Two more rows under the timeline on a phone */
    .compact .custom-subs.subs-up {
        bottom: calc(128px + env(safe-area-inset-bottom));
    }
    .custom-sub-line {
        font-family: 'Segoe UI', Tahoma, sans-serif;
        color: #ffffff;
        font-weight: 700;
        line-height: 1.1;
        padding: 0 0.15em;
        max-width: 100%;
        display: inline-block;
        text-align: center;
        font-style: normal;
        text-shadow:
            0.05em 0.05em 0 #000,
            -0.05em -0.05em 0 #000,
            0.05em -0.05em 0 #000,
            -0.05em 0.05em 0 #000,
            0 0.08em 0.12em rgba(0, 0, 0, 0.7);
    }
    .custom-subs :global(.w) {
        pointer-events: auto;
        /* a word catches the mouse a little beyond its letters, half the gap to the next */
        padding: 0.08em 0.12em;
        margin: 0 -0.12em;
        border-radius: 0.15em;
        transition:
            background-color 0.12s,
            box-shadow 0.12s;
    }
    .custom-subs :global(.w:hover) {
        background-color: rgba(255, 255, 255, 0.16);
    }
    .custom-subs :global(.w.is-hl) {
        background-color: rgba(255, 196, 0, 0.42);
        box-shadow: 0 0 0 0.08em rgba(255, 196, 0, 0.42);
    }
    .custom-sub-second.is-blurred {
        filter: blur(0.32em);
        pointer-events: auto;
        cursor: pointer;
        transition: filter 0.15s;
    }
    .custom-sub-second.is-blurred:hover {
        filter: none;
    }
    .custom-subs :global(.w[data-s='new']) {
        text-decoration: underline dotted rgba(140, 190, 255, 0.85);
        text-decoration-thickness: 0.07em;
        text-underline-offset: 0.18em;
    }
    .custom-subs :global(.w[data-s='learning']) {
        color: #ffd666;
    }
    .custom-subs :global(.w) {
        cursor: pointer;
    }
    .custom-sub-second {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 2px;
        margin-bottom: 0.35em;
        opacity: 0.82;
    }
    .custom-subs.sub-small .custom-sub-second .custom-sub-line {
        font-size: clamp(14px, 3vh, 36px);
    }
    .custom-subs.sub-medium .custom-sub-second .custom-sub-line {
        font-size: clamp(17px, 3.6vh, 42px);
    }
    .custom-subs.sub-large .custom-sub-second .custom-sub-line {
        font-size: clamp(22px, 4.6vh, 52px);
    }
    .custom-subs.sub-small .custom-sub-line {
        font-size: clamp(18px, 4vh, 48px);
    }
    .custom-subs.sub-medium .custom-sub-line {
        font-size: clamp(23px, 5vh, 56px);
    }
    .custom-subs.sub-large .custom-sub-line {
        font-size: clamp(30px, 6.5vh, 72px);
    }
    .custom-subs.sub-color-white .custom-sub-line {
        color: #ffffff;
    }
    .custom-subs.sub-color-yellow .custom-sub-line {
        color: #ffd700;
    }
    .custom-subs.sub-color-cyan .custom-sub-line {
        color: #00ffff;
    }
    .custom-subs.sub-color-green .custom-sub-line {
        color: #00ff00;
    }
    .custom-subs.sub-bg-transparent .custom-sub-line {
        background: transparent;
    }
    .custom-subs.sub-bg-shadow .custom-sub-line {
        background: transparent;
        text-shadow: 0 3px 4px rgba(0, 0, 0, 0.95);
    }
    .custom-subs.sub-bg-box .custom-sub-line {
        -webkit-text-stroke: 0;
        text-shadow: none;
    }
    .custom-subs.sub-bg-box.sub-bgc-black.sub-bgo-50 .custom-sub-line {
        background: rgba(0, 0, 0, 0.5);
    }
    .custom-subs.sub-bg-box.sub-bgc-black.sub-bgo-75 .custom-sub-line {
        background: rgba(0, 0, 0, 0.75);
    }
    .custom-subs.sub-bg-box.sub-bgc-black.sub-bgo-100 .custom-sub-line {
        background: rgba(0, 0, 0, 1);
    }
    .custom-subs.sub-bg-box.sub-bgc-white.sub-bgo-50 .custom-sub-line {
        background: rgba(255, 255, 255, 0.5);
        color: #000;
    }
    .custom-subs.sub-bg-box.sub-bgc-white.sub-bgo-75 .custom-sub-line {
        background: rgba(255, 255, 255, 0.75);
        color: #000;
    }
    .custom-subs.sub-bg-box.sub-bgc-white.sub-bgo-100 .custom-sub-line {
        background: rgba(255, 255, 255, 1);
        color: #000;
    }
    .custom-subs.sub-bg-box.sub-bgc-yellow.sub-bgo-50 .custom-sub-line {
        background: rgba(180, 150, 0, 0.5);
    }
    .custom-subs.sub-bg-box.sub-bgc-yellow.sub-bgo-75 .custom-sub-line {
        background: rgba(180, 150, 0, 0.75);
    }
    .custom-subs.sub-bg-box.sub-bgc-yellow.sub-bgo-100 .custom-sub-line {
        background: rgba(180, 150, 0, 1);
    }
    .custom-subs.sub-bg-box.sub-bgc-cyan.sub-bgo-50 .custom-sub-line {
        background: rgba(0, 150, 150, 0.5);
    }
    .custom-subs.sub-bg-box.sub-bgc-cyan.sub-bgo-75 .custom-sub-line {
        background: rgba(0, 150, 150, 0.75);
    }
    .custom-subs.sub-bg-box.sub-bgc-cyan.sub-bgo-100 .custom-sub-line {
        background: rgba(0, 150, 150, 1);
    }
    .custom-subs.sub-bg-box.sub-bgc-green.sub-bgo-50 .custom-sub-line {
        background: rgba(0, 120, 0, 0.5);
    }
    .custom-subs.sub-bg-box.sub-bgc-green.sub-bgo-75 .custom-sub-line {
        background: rgba(0, 120, 0, 0.75);
    }
    .custom-subs.sub-bg-box.sub-bgc-green.sub-bgo-100 .custom-sub-line {
        background: rgba(0, 120, 0, 1);
    }
    video.sub-color-white::cue {
        color: #ffffff;
    }
    video.sub-color-yellow::cue {
        color: #ffd700;
    }
    video.sub-color-cyan::cue {
        color: #00ffff;
    }
    video.sub-color-green::cue {
        color: #00ff00;
    }
    video.sub-bg-transparent::cue {
        background: transparent;
    }
    video.sub-bg-shadow::cue {
        background: transparent;
        text-shadow:
            3px 3px 2px rgba(0, 0, 0, 1),
            -3px -3px 2px rgba(0, 0, 0, 1),
            3px -3px 2px rgba(0, 0, 0, 1),
            -3px 3px 2px rgba(0, 0, 0, 1),
            0 0 8px rgba(0, 0, 0, 0.9);
    }
    video.sub-bg-box::cue {
        text-shadow: none;
    }
    video.sub-bg-box.sub-bgc-black.sub-bgo-50::cue {
        background: rgba(0, 0, 0, 0.5);
    }
    video.sub-bg-box.sub-bgc-black.sub-bgo-75::cue {
        background: rgba(0, 0, 0, 0.75);
    }
    video.sub-bg-box.sub-bgc-black.sub-bgo-100::cue {
        background: rgba(0, 0, 0, 1);
    }
    video.sub-bg-box.sub-bgc-white.sub-bgo-50::cue {
        background: rgba(255, 255, 255, 0.5);
    }
    video.sub-bg-box.sub-bgc-white.sub-bgo-75::cue {
        background: rgba(255, 255, 255, 0.75);
    }
    video.sub-bg-box.sub-bgc-white.sub-bgo-100::cue {
        background: rgba(255, 255, 255, 1);
    }
    video.sub-bg-box.sub-bgc-yellow.sub-bgo-50::cue {
        background: rgba(180, 150, 0, 0.5);
    }
    video.sub-bg-box.sub-bgc-yellow.sub-bgo-75::cue {
        background: rgba(180, 150, 0, 0.75);
    }
    video.sub-bg-box.sub-bgc-yellow.sub-bgo-100::cue {
        background: rgba(180, 150, 0, 1);
    }
    video.sub-bg-box.sub-bgc-cyan.sub-bgo-50::cue {
        background: rgba(0, 150, 150, 0.5);
    }
    video.sub-bg-box.sub-bgc-cyan.sub-bgo-75::cue {
        background: rgba(0, 150, 150, 0.75);
    }
    video.sub-bg-box.sub-bgc-cyan.sub-bgo-100::cue {
        background: rgba(0, 150, 150, 1);
    }
    video.sub-bg-box.sub-bgc-green.sub-bgo-50::cue {
        background: rgba(0, 120, 0, 0.5);
    }
    video.sub-bg-box.sub-bgc-green.sub-bgo-75::cue {
        background: rgba(0, 120, 0, 0.75);
    }
    video.sub-bg-box.sub-bgc-green.sub-bgo-100::cue {
        background: rgba(0, 120, 0, 1);
    }
    video.sub-small::cue {
        font-size: 0.9em;
    }
    video.sub-medium::cue {
        font-size: 1.15em;
    }
    video.sub-large::cue {
        font-size: 1.5em;
    }
    :global(video::-webkit-media-text-track-container) {
        transition: transform 0.3s ease;
        transform: translateY(var(--sub-y, 0px));
    }
    :global(video.sub-small::-webkit-media-text-track-container) {
        transform: translateY(calc(-8px + var(--sub-y, 0px)));
    }
    :global(video.sub-medium::-webkit-media-text-track-container) {
        transform: translateY(calc(-3px + var(--sub-y, 0px)));
    }
    :global(video.sub-large::-webkit-media-text-track-container) {
        transform: translateY(calc(18px + var(--sub-y, 0px)));
    }
    :global(video.subs-up.sub-small::-webkit-media-text-track-container) {
        transform: translateY(calc(-74px + var(--sub-y, 0px)));
    }
    :global(video.subs-up::-webkit-media-text-track-container) {
        transform: translateY(calc(-66px + var(--sub-y, 0px)));
    }
    :global(video.subs-up.sub-medium::-webkit-media-text-track-container) {
        transform: translateY(calc(-70px + var(--sub-y, 0px)));
    }
    :global(video.subs-up.sub-large::-webkit-media-text-track-container) {
        transform: translateY(calc(-62px + var(--sub-y, 0px)));
    }

    /* Two fingers change the picture, not the zoom of the page */
    .pw-pl-root {
        touch-action: pan-x pan-y;
    }
    .pw-pl-root:is(:focus, :focus-visible),
    [data-area]:is(:focus, :focus-visible) {
        outline: none;
    }
</style>
