/** Full screen for the whole page. */
class Fullscreen {
    active = $state(false);
    supported = $state(false);

    /** Follows the state of the browser. Use as an effect: full screen ends with it. */
    follow = () => {
        this.supported = !!document.documentElement.requestFullscreen;
        const update = () => (this.active = !!document.fullscreenElement);
        update();
        document.addEventListener('fullscreenchange', update);
        return () => {
            document.removeEventListener('fullscreenchange', update);
            this.leave();
        };
    };

    toggle = () => {
        if (document.fullscreenElement) this.leave();
        else document.documentElement.requestFullscreen().catch((e) => console.warn('[fullscreen]', e));
    };

    leave() {
        if (document.fullscreenElement) document.exitFullscreen().catch((e) => console.warn('[fullscreen]', e));
    }
}

export const fullscreen = new Fullscreen();
