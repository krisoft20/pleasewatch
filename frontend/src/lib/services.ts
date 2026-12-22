import type { AdminSettings, AdminSettingsUpdate } from '#lib/api.ts';
import type { IconName } from '#lib/components/Icon.svelte';

/** Services set up by an administrator, and the commands that start them outside docker compose. */

export type ServiceId = 'tmdb' | 'omdb' | 'wyzie' | 'qbit' | 'jackett' | 'prowlarr';

type FlagOf<T> = { [K in keyof T]-?: T[K] extends boolean ? K : never }[keyof T];
type TextOf<T> = { [K in keyof T]-?: T[K] extends string ? K : never }[keyof T];

export type ServiceField = {
    key: keyof AdminSettingsUpdate;
    /** End of the translation key: `services.field.{label}`. */
    label: 'key' | 'url' | 'user' | 'password';
    /** Setting with the saved value. */
    saved?: TextOf<AdminSettings>;
    /** Setting that says a secret is stored. The secret itself is never sent back. */
    stored?: FlagOf<AdminSettings>;
    example?: string;
    /** Set by docker compose, so it is folded away. */
    preset?: boolean;
};

/** Services that take several keys, used in turn. */
export type ServiceKeys = {
    masked: 'omdb_keys_masked' | 'wyzie_keys_masked';
    full: 'omdb_keys_full' | 'wyzie_keys_full';
    add: keyof AdminSettingsUpdate;
    remove: keyof AdminSettingsUpdate;
};

export type Service = {
    id: ServiceId;
    name: string;
    icon: IconName;
    ready: FlagOf<AdminSettings>;
    /** Page where a key is issued. */
    site?: string;
    /** Address of the service's own panel, passed through this server. */
    panel?: string;
    fields: ServiceField[];
    keys?: ServiceKeys;
    guide?: boolean;
};

export const PORTS = { jackett: 9117, prowlarr: 9696, qbit: 8080 } as const;
export type HostedId = keyof typeof PORTS;

export const SERVICES: Record<ServiceId, Service> = {
    tmdb: {
        id: 'tmdb',
        name: 'TMDB',
        icon: 'film',
        ready: 'tmdb_ready',
        site: 'https://www.themoviedb.org/settings/api',
        fields: [{ key: 'tmdb_api_key', label: 'key', stored: 'tmdb_api_key_set' }]
    },
    omdb: {
        id: 'omdb',
        name: 'OMDb',
        icon: 'anime',
        ready: 'omdb_ready',
        site: 'https://www.omdbapi.com/apikey.aspx',
        fields: [],
        keys: {
            masked: 'omdb_keys_masked',
            full: 'omdb_keys_full',
            add: 'omdb_key_add',
            remove: 'omdb_key_remove_mask'
        }
    },
    wyzie: {
        id: 'wyzie',
        name: 'Wyzie',
        icon: 'translate',
        ready: 'wyzie_ready',
        site: 'https://sub.wyzie.io/redeem',
        fields: [],
        keys: {
            masked: 'wyzie_keys_masked',
            full: 'wyzie_keys_full',
            add: 'wyzie_key_add',
            remove: 'wyzie_key_remove_mask'
        }
    },
    qbit: {
        id: 'qbit',
        name: 'qBittorrent',
        icon: 'download',
        ready: 'qbit_ready',
        guide: true,
        fields: [
            { key: 'qbit_user', label: 'user', saved: 'qbit_user', example: 'admin' },
            { key: 'qbit_pass', label: 'password', stored: 'qbit_pass_set' },
            {
                key: 'qbit_url',
                label: 'url',
                saved: 'qbit_url',
                example: `http://qbittorrent:${PORTS.qbit}`,
                preset: true
            }
        ]
    },
    jackett: {
        id: 'jackett',
        name: 'Jackett',
        icon: 'magnet',
        ready: 'jackett_ready',
        panel: '/jackett/UI/Dashboard',
        guide: true,
        fields: [
            { key: 'jackett_api_key', label: 'key', stored: 'jackett_api_key_set' },
            {
                key: 'jackett_url',
                label: 'url',
                saved: 'jackett_url',
                example: `http://jackett:${PORTS.jackett}`,
                preset: true
            }
        ]
    },
    prowlarr: {
        id: 'prowlarr',
        name: 'Prowlarr',
        icon: 'magnet',
        ready: 'prowlarr_ready',
        panel: '/prowlarr/',
        guide: true,
        fields: [
            { key: 'prowlarr_api_key', label: 'key', stored: 'prowlarr_api_key_set' },
            {
                key: 'prowlarr_url',
                label: 'url',
                saved: 'prowlarr_url',
                example: `http://prowlarr:${PORTS.prowlarr}`,
                preset: true
            }
        ]
    }
};

export const METADATA_SERVICES: ServiceId[] = ['tmdb', 'omdb', 'wyzie'];
export const DOWNLOAD_SERVICES: ServiceId[] = ['qbit', 'jackett', 'prowlarr'];

/** Address of a service on the computer that serves this page. */
export function localUrl(id: HostedId): string {
    return `http://${location.hostname}:${PORTS[id]}`;
}

export type Shell = 'unix' | 'pwsh' | 'cmd';
export const SHELLS: { value: Shell; label: string }[] = [
    { value: 'unix', label: 'Linux / macOS' },
    { value: 'pwsh', label: 'PowerShell' },
    { value: 'cmd', label: 'cmd' }
];

export function currentShell(): Shell {
    return /win/i.test(navigator.userAgent) ? 'pwsh' : 'unix';
}

const DOWNLOADS_DIR: Record<Shell, string> = {
    unix: '$(pwd)/media',
    pwsh: '${PWD}\\media',
    cmd: '%cd%\\media'
};

const TORRENT_PORT = 6881;

/** `docker run` command for a service with a container of its own. */
export function dockerCommand(id: 'jackett' | 'qbit', shell: Shell): string {
    const port = `${PORTS[id]}:${PORTS[id]}`;
    const parts =
        id === 'jackett'
            ? ['--name jackett', `-p ${port}`, '-v jackett-config:/config']
            : [
                  '--name qbittorrent',
                  `-p ${port}`,
                  `-p ${TORRENT_PORT}:${TORRENT_PORT}`,
                  `-p ${TORRENT_PORT}:${TORRENT_PORT}/udp`,
                  `-e WEBUI_PORT=${PORTS.qbit}`,
                  '-v qbit-config:/config',
                  `-v "${DOWNLOADS_DIR[shell]}:/downloads"`
              ];
    const image = `lscr.io/linuxserver/${id === 'qbit' ? 'qbittorrent' : 'jackett'}`;
    return ['docker run -d', ...parts, '--restart unless-stopped', image].join(' ');
}

const FIND_PASSWORD: Record<Shell, string> = {
    unix: 'grep -i password',
    pwsh: 'Select-String password',
    cmd: 'findstr /i password'
};

/** Prints the temporary password from the first start of the qBittorrent container. */
export function passwordCommand(shell: Shell): string {
    return `docker logs qbittorrent 2>&1 | ${FIND_PASSWORD[shell]}`;
}

/** Providers in the list of gluetun, the VPN container. */
export const VPN_PROVIDERS = [
    { value: 'mullvad', label: 'Mullvad' },
    { value: 'protonvpn', label: 'Proton VPN' },
    { value: 'surfshark', label: 'Surfshark' },
    { value: 'nordvpn', label: 'NordVPN (OpenVPN)' },
    { value: 'pia', label: 'Private Internet Access (OpenVPN)' },
    { value: 'other', label: '' }
];

export const WIREGUARD_EXAMPLE = [
    '[Interface]',
    'PrivateKey = ...',
    'Address = 10.x.x.x/32',
    '',
    '[Peer]',
    'PublicKey = ...',
    'Endpoint = ...'
].join('\n');

/** Private key and IPv4 addresses from a WireGuard file. Null when one of them is missing. */
export function readWireguard(text: string): { key: string; addresses: string } | null {
    const values = new Map<string, string>();
    for (const raw of text.split(/\r?\n/)) {
        const line = raw.trim();
        const at = line.indexOf('=');
        if (at < 0 || line.startsWith('#')) continue;
        values.set(line.slice(0, at).trim().toLowerCase(), line.slice(at + 1).trim());
    }
    const key = values.get('privatekey') ?? '';
    const addresses = (values.get('address') ?? '')
        .split(',')
        .map((address) => address.trim())
        .filter((address) => address && !address.includes(':'))
        .join(',');
    return key && addresses ? { key, addresses } : null;
}
