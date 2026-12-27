/** Keys and gestures of the player. Key handling, the help list and the tooltips use this one table. */

export type PlayerAction =
    | 'space'
    | 'toggle'
    | 'back'
    | 'forward'
    | 'slower'
    | 'faster'
    | 'frameBack'
    | 'frameForward'
    | 'louder'
    | 'quieter'
    | 'mute'
    | 'fullscreen'
    | 'glow'
    | 'help'
    | 'close'
    | 'subsLater'
    | 'subsEarlier'
    | 'replay'
    | 'linePrevious'
    | 'lineNext'
    | 'lineAgain'
    | 'translation';

type Bind = readonly [key: string, action: PlayerAction];
/** `label` and `how` are translation keys, `how` describes a gesture or how a key is pressed. */
type Row = { label: string; binds?: readonly Bind[]; how?: string; learnOnly?: boolean };
type Input = 'keys' | 'mouse' | 'touch';
export type HelpGroup = { label: string; input: Input; rows: readonly Row[] };

const GROUPS: readonly HelpGroup[] = [
    {
        label: 'help.playback',
        input: 'keys',
        rows: [
            {
                label: 'player.toggle',
                binds: [
                    [' ', 'space'],
                    ['k', 'toggle']
                ]
            },
            { label: 'help.hold', binds: [[' ', 'space']], how: 'help.how.hold' },
            {
                label: 'help.jump',
                binds: [
                    ['arrowleft', 'back'],
                    ['arrowright', 'forward'],
                    ['j', 'back'],
                    ['l', 'forward']
                ]
            },
            {
                label: 'help.speed',
                binds: [
                    ['[', 'slower'],
                    [']', 'faster']
                ]
            },
            {
                label: 'help.frame',
                binds: [
                    [',', 'frameBack'],
                    ['.', 'frameForward']
                ]
            }
        ]
    },
    {
        label: 'help.sound_screen',
        input: 'keys',
        rows: [
            {
                label: 'help.volume',
                binds: [
                    ['arrowup', 'louder'],
                    ['arrowdown', 'quieter']
                ]
            },
            { label: 'player.mute', binds: [['m', 'mute']] },
            { label: 'reader.fullscreen', binds: [['f', 'fullscreen']] },
            { label: 'help.glow', binds: [['b', 'glow']] },
            { label: 'help.close', binds: [['escape', 'close']] },
            { label: 'help.this', binds: [['?', 'help']] }
        ]
    },
    {
        label: 'help.mouse',
        input: 'mouse',
        rows: [
            { label: 'player.toggle', how: 'help.how.click' },
            { label: 'reader.fullscreen', how: 'help.how.double_click' },
            { label: 'help.hold', how: 'help.how.hold' }
        ]
    },
    {
        label: 'help.touch',
        input: 'touch',
        rows: [
            { label: 'help.buttons', how: 'help.how.tap' },
            { label: 'help.jump', how: 'help.how.double_tap' },
            { label: 'help.hold', how: 'help.how.hold' },
            { label: 'help.pinch', how: 'help.how.pinch' }
        ]
    },
    {
        label: 'player.subtitles',
        input: 'keys',
        rows: [
            { label: 'help.replay', binds: [['w', 'replay']] },
            {
                label: 'help.subs_shift',
                binds: [
                    ['z', 'subsLater'],
                    ['x', 'subsEarlier']
                ]
            },
            {
                label: 'help.line',
                learnOnly: true,
                binds: [
                    ['a', 'linePrevious'],
                    ['d', 'lineNext']
                ]
            },
            { label: 'help.line_again', learnOnly: true, binds: [['s', 'lineAgain']] },
            { label: 'help.translation', learnOnly: true, binds: [['r', 'translation']] }
        ]
    }
];

const BINDS = new Map(
    GROUPS.flatMap(({ rows }) => rows).flatMap(({ binds = [], learnOnly = false }) =>
        binds.map(([key, action]) => [key, { action, learnOnly }] as const)
    )
);

/** Combinations with Ctrl, Alt or Cmd belong to the browser. */
export function keyBind(e: KeyboardEvent) {
    return e.ctrlKey || e.altKey || e.metaKey ? undefined : BINDS.get(e.key.toLowerCase());
}

const touch = () => 'ontouchend' in window;
/** False on phones and tablets without a mouse. */
export const hasKeys = () => !touch() || matchMedia('(any-pointer: fine)').matches;

export function helpGroups(learnOn: boolean): HelpGroup[] {
    const inputs: Record<Input, boolean> = { keys: true, mouse: !touch(), touch: touch() };
    return GROUPS.filter((group) => inputs[group.input]).map((group) => ({
        ...group,
        rows: group.rows.filter((row) => learnOn || !row.learnOnly)
    }));
}

const KEY_NAMES: Record<string, string> = {
    arrowleft: '←',
    arrowright: '→',
    arrowup: '↑',
    arrowdown: '↓',
    escape: 'Esc'
};

/** The space bar has a translated name: `help.space`. */
export function keyName(key: string, space: string): string {
    return key === ' ' ? space : (KEY_NAMES[key] ?? key.toUpperCase());
}

/** "Full screen (F)" */
export function withKey(label: string, action: PlayerAction): string {
    const key = [...BINDS].find(([, bind]) => bind.action === action)?.[0];
    return key ? `${label} (${keyName(key, '')})` : label;
}
