# SPEC: Trayse pitch, storyline C "47,701.44"

GOAL:    A judge who has never heard of Trayse can say, after 2.5 minutes: "the creator can't decide the outcome, the program checks the price itself, and I can verify the rules in my browser", and believes it runs because they saw it run.
OUTPUT:  HyperFrames, 1920 x 1080, 30 fps, narrated (HeyGen Voice Turbo), music bed under the voice at ~0.14.
TIME:    ~140 s x 30 = ~4,200 frames. The voice is the clock: each beat starts on its anchor word (SCRIPT.md); retime after the voice is generated.

LOOK:    The app's own world: white ground #FFFFFF with neutral-50 #F6F7F7 panels, ink #0A0D0C, hairlines #DCE0DE.
         Accent Trayse Green #25C98F only on: the verdict ("Yes", "Match", "Final"), the end card block. Green text on white uses #0A7D57.
         Refusal red #E5373F only on the one rejected transaction.
         Display: Outfit 800, 120-300 px for hero numbers and titles, tracking -3%.
         Interface: Geist 400/500 at the app's real sizes x1.6-2 when isolated (never under 28 px for read text).
         Numbers, hashes, addresses: Geist Mono 500.
         Brand accent: Geist Pixel Square, only for "STEP n" labels as the app uses it.
         Medium: real product UI. Cards 14 px radius, 1 px #DCE0DE border, no shadows except the floating Verify dialog (0 24px 48px rgba(10,13,12,.12)).
OBJECTS: the number 47,701.44 (Geist Mono, the hero); the Pyth price update (an account card with its real fields);
         the resolve transaction (signature 5nAaPC4A…5LzVE9N2); the market page (real capture);
         the create form (rebuilt with its real labels: STEP 1 Choose a template / STEP 2 Set the parameters / STEP 3 Preview);
         the Verify the rules dialog (real labels and the real hashes); the resolution timeline (Registered 08:16, Outcome posted 08:18, Final);
         the rejected post (6010 CreatorCannotResolve, its real message); the TRAYSE wordmark (brand file).
MOTION:  The film is one continuous zoom OUT, layer by layer: each layer is revealed as the context of the previous one.
         Camera pull-backs: 0.7-0.9 s, power2.inOut, the outgoing layer shrinking into its slot in the next layer (scale 1 -> ~0.3), 8 px blur at mid-move.
         Arrivals: expo.out 0.5 s. Exits: 0.25 s power3.in. Titles: per word blur 6 px -> 0 in 0.13 s, 0.07 s apart; once landed, dead still.
         Number roll for 47,701.44: digits settle left to right, 1 frame apart.
SHOTS:   see SCRIPT.md (one scene per beat, frame ranges set after the voice).
         1 hook: 47,701.44 full width -> pull back: "≥ $47,580 -> Yes"
         2 the number lives in the Pyth update -> the update lives in the resolve transaction -> "Checked in your browser"
         3 tension: three ways markets break, one sentence at a time, each on the same stage (blur swap), no cards
         4 reveal: TRAYSE as type, the one-line promise
         5 the rules: question assembles from fields (create form) -> locked hash -> Verify dialog: Match
         6 the creator: a post signed by the creator -> red 6010 CreatorCannotResolve; then timeline with the dispute window; expiry void
         7 the maths: Yes/No bars from the market; "521,664 reference points · 0 wrong-side results"
         8 why Solana: two lines over the market page
         9 built this week: the markets list (real), with devnet facts landing one by one
         10 claim + end card: the wordmark carried in on the green block; demo URL and repo
BANNED:  dark void; glow, particles, gradients; cream paper + serif; three cards in a row; KPI grids; a title over a dimmed screenshot;
         the logo docked in a corner; everything fading/sliding up; text moving while read; invented UI or numbers;
         any claim not in README.md (no mainnet, no private markets, no audit).
QA:      frame 0 shows 47,701.44 large (thumbnail); every on-screen number matches README.md/deployments; the Verify hashes are the real ones;
         text >= 28 px; end card holds >= 2.5 s; total <= 180 s.
