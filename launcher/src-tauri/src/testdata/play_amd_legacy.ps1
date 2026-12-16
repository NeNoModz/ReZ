# Synthetic parser fixture for releases before beta.23. Read as plain text in tests only.
param(
    [ValidateSet('series-x','series-s')][string]$Console='series-x',
    [ValidateSet('default','1080p-to-1440p','native-1440p','1080p-fsr')][string]$Picture='default',
    [switch]$FsrFrameGeneration, [switch]$FrameGenerationStartOff, [switch]$FsrFallback,
    [ValidateSet('none','cap-20','fewer-threads','rt-lite','b16-normal','b17-light')][string]$Experiment='none',
    [string]$RuntimeSwitches
)
$defaults = [ordered]@{ REZ_LOOP_GUARD = '0'; REZ_BVH_SKIP = '1' }
function Get-ExperimentSwitches {
    switch ($Experiment) {
        'cap-20' { return [ordered]@{ REZ_FPS_CAP = '20' } }
        'fewer-threads' { return [ordered]@{ REZ_THREADS = '4' } }
        'rt-lite' { return [ordered]@{ REZ_RT_NATIVE = '1'; REZ_BVH_HELD_MB = '1536' } }
        'b16-normal' { return [ordered]@{ REZ_LOOP_GUARD = '1' } }
        'b17-light' { return [ordered]@{ REZ_TEST_LIST = '1,2' } }
    }
}

$menuAllowed = [ordered]@{
    REZ_MENU_PICTURE = @('series-s-fsr','series-s','1080p-to-1440p','native-1440p','series-x','1080p-fsr')
    REZ_MENU_FSR_QUALITY = @('quality','balanced','performance')
    REZ_FSR_VERSION = @('','3.1','4')
    REZ_MENU_FRAMEGEN = @('0','2')
    REZ_FPS_LINE = @('0','1')
    REZ_PANEL = @('0','1')
    REZ_AMBIENT_FLOOR = @('0','low','medium','high')
    REZ_FULLSCREEN = @('','1')
    REZ_MOUSE_CAPTURE = @('','0','1')
    REZ_FPS_CAP = @('','20','24','30','40','50','60','90','120','144')
    REZ_IME_ENGLISH = @('','1')
    REZ_DISCORD_PRESENCE = @('','0')
    REZ_ANISOTROPY = @('','16','title')
    REZ_MOUSE_SENSITIVITY = @('0.5','1','1.5','2','3')
    REZ_MOUSE_INVERT_Y = @('0','1')
    REZ_KEY_A = @('','32','69','70')
    REZ_KEY_B = @('','27','71','81')
    REZ_KEY_X = @('','82','69','70')
    REZ_KEY_Y = @('','84','81','71')
    REZ_PAD_A = @('','B','X','Y')
    REZ_PAD_B = @('','A','X','Y')
    REZ_PAD_X = @('','A','B','Y')
    REZ_PAD_Y = @('','A','B','X')
}
