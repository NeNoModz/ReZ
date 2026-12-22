[CmdletBinding()]
param([string]$GameDirectory,[switch]$SelfTest)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
# Read-only diagnostic. The pinned converter writes XML into a unique temp folder;
# the report contains only bounded references, not XML, binary game assets, or paths.
function Scalar([string]$v){
    $v=$v.Trim()
    if($v.Length -le 160 -and $v -match '^[a-zA-Z0-9_+.:-]+$'){return $v}
    return ''
}
function Tokens([string]$s){
    $raw=$s.Trim().ToLowerInvariant()
    if(!$raw){return}
    $a=$raw -replace '^_?0x',''
    $out=New-Object 'System.Collections.Generic.List[string]'
    $out.Add($raw)
    if($a -match '^[0-9a-f]{8,16}$'){
        $out.Add($a);$out.Add('0x'+$a)
    }
    [uint64]$u=0
    if($raw -match '^\d+$' -and [uint64]::TryParse($raw,[ref]$u)){
        $h=if($u -le [uint32]::MaxValue){'{0:x8}' -f $u}else{'{0:x16}' -f $u}
        $out.Add($h);$out.Add('0x'+$h)
    }elseif($raw -match '^-\d+$'){
        [int64]$i=0
        if([int64]::TryParse($raw,[ref]$i)){
            if($i -ge [int32]::MinValue){$h='{0:x8}' -f ([BitConverter]::ToUInt32([BitConverter]::GetBytes([int32]$i),0))}
            else{$h='{0:x16}' -f ([BitConverter]::ToUInt64([BitConverter]::GetBytes($i),0))}
            $out.Add($h);$out.Add('0x'+$h)
        }
    }
    return @($out.ToArray())
}
function Field([string]$n){
    $a=$n.ToLowerInvariant() -replace '^_?0x',''
    switch($a){
        '65121749' {return 'KitHash'}
        '080eec39' {return 'KitParent'}
        '41acf8eb' {return 'Drawable'}
        'e7cb9e1b' {return 'StateDrawables'}
        'b70a22c1' {return 'StateOverrides'}
        '7deba6f8' {return 'OverrideValue'}
        '3d780b74' {return 'DrawableOverride'}
        '12f85293' {return 'KitProperties'}
        'kitname' {return 'KitHash'}
        'kithash' {return 'KitHash'}
        'kitparent' {return 'KitParent'}
        'drawablename' {return 'Drawable'}
        'drawable' {return 'Drawable'}
        'albedo' {return 'Albedo'}
        'bumptex' {return 'Normal'}
        'normal' {return 'Normal'}
        'material' {return 'Material'}
        'garmentpreset' {return 'GarmentPreset'}
        'key' {return 'Key'}
        'name' {return 'Name'}
        'value' {return 'Value'}
        'index' {return 'Index'}
        'fc24d9c5' {return 'ColourParameters'}
        '4a1ebc36' {return 'SurfaceSlots'}
        'aadeb53e' {return 'ParameterSlot'}
        default {
            if($script:fieldHashes.ContainsKey($a)){return $script:fieldHashes[$a]}
            return ''
        }
    }
}
$script:fieldHashes=@{}
function CaseHash([string]$n){
    # Case-sensitive Jenkins one-at-a-time with explicit uint32 wrap.
    [uint64]$h=0
    foreach($b in [Text.Encoding]::ASCII.GetBytes($n)){
        $h=($h+$b) -band 4294967295L
        $h=($h+($h -shl 10)) -band 4294967295L
        $h=$h -bxor ($h -shr 6)
    }
    $h=($h+($h -shl 3)) -band 4294967295L
    $h=$h -bxor ($h -shr 11)
    $h=($h+($h -shl 15)) -band 4294967295L
    return ('{0:x8}' -f $h)
}
foreach($name in 'Albedo','Normal','Material','GarmentPreset','Name','Value','Index','TilePresets','SurfacePresets','States'){
    $script:fieldHashes[(CaseHash $name)]=$name
}
# Resolve the known extensionless archive-entry hash, not the PSIN payload magic.
function FindEntry($lines,[string]$hash){
    $hits=New-Object 'System.Collections.Generic.List[object]'
    foreach($line in @($lines)){
        if(!("$line" -match ('"hash"\s*:\s*"'+[regex]::Escape($hash)+'"'))){continue}
        try{$row=ConvertFrom-Json -InputObject "$line"}catch{continue}
        if($row.hash -ieq $hash -and $row.type -ne 'rpf'){
            $hits.Add(@{hash=$hash;type=[string]$row.type;size=[long]$row.size})
        }
    }
    return @($hits.ToArray())
}
function XmlStatus([string]$XmlPath){
    $r=[IO.File]::OpenText($XmlPath)
    try{
        $block=New-Object char[] 1024
        $n=$r.ReadBlock($block,0,$block.Length)
        if($n -eq 0){return 'empty_xml'}
        $head=-join $block
        if($head.Contains('PSIN schema: the instance data is not decoded')){return 'schema_only'}
        return 'instance_xml'
    }finally{$r.Dispose()}
}
function Scan([string]$XmlPath,[hashtable]$Targets){
    $settings=New-Object Xml.XmlReaderSettings
    $settings.DtdProcessing=[Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver=$null
    $settings.MaxCharactersInDocument=300000000
    $settings.IgnoreComments=$true
    $reader=[Xml.XmlReader]::Create($XmlPath,$settings)
    $stack=New-Object 'System.Collections.Generic.List[object]'
    $results=New-Object 'System.Collections.Generic.List[object]'
    function Complete($frame){
        $name=Field $frame.name
        $value=Scalar $frame.value
        $matches=@()
        if($value){foreach($tok in @(Tokens $value)){if($Targets.ContainsKey($tok)){$matches+=@($Targets[$tok])}}}
        foreach($attr in $frame.attrs){
            $tag=Field $attr.name
            if($tag -and $frame.fields.Count -lt 48){$frame.fields.Add(@{field=$tag;value=$attr.value})}
            foreach($tok in @(Tokens $attr.value)){if($Targets.ContainsKey($tok)){$matches+=@($Targets[$tok])}}
        }
        if($name -and $value -and $frame.fields.Count -lt 48){$frame.fields.Add(@{field=$name;value=$value})}
        if($matches.Count -gt 0 -and $results.Count -lt 120){
            $row=@{target=@($matches|Sort-Object -Unique);matchedField=$frame.name;matchedValue=$value;contexts=(New-Object 'System.Collections.Generic.List[object]')}
            $results.Add($row);$frame.rows.Add($row)
        }
        # Attach only the scalar fields at this level, not a whole game XML subtree.
        # Ancestors with <Item> arrays are allowed, but no unrelated children are copied.
        foreach($row in $frame.rows){
            if($row.contexts.Count -lt 8 -and $frame.fields.Count -gt 0){
                $row.contexts.Add(@{node=$frame.name;fields=@($frame.fields.ToArray())})
            }
        }
        if($stack.Count -gt 0){
            $parent=$stack[$stack.Count-1]
            if($name -and $value -and $parent.fields.Count -lt 48){$parent.fields.Add(@{field=$name;value=$value})}
            # PSIN variant can put scalar value in attributes rather than element text.
            if($name -and !$value -and $parent.fields.Count -lt 48){
                foreach($a in $frame.attrs){if($a.name -eq 'value'){$parent.fields.Add(@{field=$name;value=$a.value});break}}
            }
            foreach($row in $frame.rows){if($parent.rows.Count -lt 120){$parent.rows.Add($row)}}
        }
    }
    try{
        while($reader.Read()){
            if($reader.NodeType -eq [Xml.XmlNodeType]::Element){
                if($reader.Depth -gt 96){throw 'Unexpected XML depth.'}
                $frame=@{name=$reader.LocalName;value='';attrs=(New-Object 'System.Collections.Generic.List[object]');fields=(New-Object 'System.Collections.Generic.List[object]');rows=(New-Object 'System.Collections.Generic.List[object]')}
                if($reader.HasAttributes){
                    while($reader.MoveToNextAttribute()){
                        $v=Scalar $reader.Value
                        if($v -and $frame.attrs.Count -lt 24){$frame.attrs.Add(@{name=$reader.LocalName;value=$v})}
                    }
                    [void]$reader.MoveToElement()
                }
                if($reader.IsEmptyElement){Complete $frame}else{$stack.Add($frame)}
            }elseif($reader.NodeType -eq [Xml.XmlNodeType]::Text -and $stack.Count -gt 0){
                $stack[$stack.Count-1].value=Scalar $reader.Value
            }elseif($reader.NodeType -eq [Xml.XmlNodeType]::EndElement -and $stack.Count -gt 0){
                $last=$stack.Count-1;$f=$stack[$last];$stack.RemoveAt($last);Complete $f
            }
        }
    }finally{$reader.Dispose()}
    return @($results.ToArray())
}
$temp=Join-Path ([IO.Path]::GetTempPath()) ('rez85-material-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temp|Out-Null
try{
    if($SelfTest){
        $fixture=Join-Path $temp 'fixture.xml'
        @'
<Root><Item><_0x65121749>0xA1234567</_0x65121749><GarmentPreset>0x98765432</GarmentPreset><States n="1"><Item><_0xE7CB9E1B><_0x41ACF8EB>0x33362B5BA05A336F</_0x41ACF8EB><Albedo>0x0000000011223344</Albedo><Normal>0x0000000044556677</Normal><Material>0x000000008899AABB</Material></_0xE7CB9E1B></Item></States></Item><Item><Drawable value="ex_dtchdt_m_00"/><Albedo>test_material</Albedo></Item></Root>
'@ | Set-Content -LiteralPath $fixture -Encoding UTF8
        $rows=@(Scan $fixture @{'33362b5ba05a336f'='torso';'0x33362b5ba05a336f'='torso';'ex_dtchdt_m_00'='model'})
        if($rows.Count -ne 2){throw "Expected 2 matches, got $($rows.Count)"}
        $encoded=ConvertTo-Json -InputObject $rows -Depth 12
        foreach($v in '0xA1234567','0x98765432','0x0000000011223344','test_material'){if(!$encoded.Contains($v)){throw "Missing $v"}}
        $decimal=([uint64]::Parse('33362b5ba05a336f',[Globalization.NumberStyles]::HexNumber)).ToString()
        if(@(Tokens $decimal) -notcontains '33362b5ba05a336f'){throw 'Unsigned decimal normalization failed'}
        if(@(Tokens '-1') -notcontains 'ffffffff'){throw 'Signed normalization failed'}
        $numeric=Join-Path $temp 'numeric.xml'
        "<Root><Item><Drawable>$decimal</Drawable><Albedo>12345678901234567890</Albedo></Item></Root>"|Set-Content -LiteralPath $numeric -Encoding UTF8
        $decimalRows=@(Scan $numeric @{'33362b5ba05a336f'='torso'})
        if($decimalRows.Count -ne 1){throw 'Decimal PSO fixture did not match'}
        $list=@('{"hash":"f06b207fe115dd02","type":"meta","size":456}', '{"hash":"4cea80659ef19fb7","type":null,"size":789}', '{"hash":"f06b207fe115dd02","type":"rpf","size":999}')
        $found=@(FindEntry $list 'f06b207fe115dd02')
        if($found.Count -ne 1 -or $found[0].type -ne 'meta'){throw 'Archive entry resolution failed'}
        $untyped=@(FindEntry $list '4cea80659ef19fb7')
        if($untyped.Count -ne 1 -or $untyped[0].type -ne ''){throw 'Untyped archive entry resolution failed'}
        '<!-- PSIN schema: the instance data is not decoded --><psin/>'|Set-Content -LiteralPath $numeric -Encoding UTF8
        if((XmlStatus $numeric) -ne 'schema_only' -or (XmlStatus $fixture) -ne 'instance_xml'){throw 'Schema-only detection failed'}
        Write-Host 'REZ85_MATERIAL_SCAN_V2_OK'
        return
    }
    if(!$GameDirectory -and $env:REZ_GAME_DIR){$GameDirectory=$env:REZ_GAME_DIR}
    if(!$GameDirectory -or !(Test-Path -LiteralPath (Join-Path $GameDirectory 'game_scarlett_master.exe') -PathType Leaf)){
        Add-Type -AssemblyName System.Windows.Forms
        $dialog=New-Object Windows.Forms.FolderBrowserDialog
        $dialog.Description='Select your MAIN GAME folder (game_scarlett_master.exe, packs.rpf and data.rpf).'
        try{if($dialog.ShowDialog() -ne [Windows.Forms.DialogResult]::OK){return};$GameDirectory=$dialog.SelectedPath}finally{$dialog.Dispose()}
    }
    $GameDirectory=[IO.Path]::GetFullPath($GameDirectory)
    $exe=Join-Path $GameDirectory 'game_scarlett_master.exe'
    if(!(Test-Path -LiteralPath $exe -PathType Leaf)){throw 'Main game EXE not found.'}
    [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
    $zip=Join-Path $PSScriptRoot 'vicerpf-v0.6.0-windows-x64.zip'
    if(!(Test-Path -LiteralPath $zip -PathType Leaf)){
        Write-Host 'Downloading the pinned read-only archive reader (~7 MB)...'
        Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/0x000NULL/vicerpf/releases/download/v0.6.0/vicerpf-v0.6.0-windows-x64.zip' -OutFile $zip
    }
    if((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant() -ne '12377a440076b35b6f9444e397cefb3d76efac1fef098b8b46d6ef232bb74441'){throw 'Reader checksum mismatch. Nothing was executed.'}
    $tools=Join-Path $temp 'tools'
    Expand-Archive -LiteralPath $zip -DestinationPath $tools
    $found=@(Get-ChildItem -LiteralPath $tools -Recurse -File -Filter vicerpf.exe)
    if($found.Count -ne 1){throw 'Pinned reader archive has unexpected layout.'}
    $tool=$found[0].FullName
    $ver=& $tool --version
    if($LASTEXITCODE -ne 0 -or "$ver".Trim() -ne 'vicerpf 0.6.0'){throw 'Reader version mismatch.'}
    $targets=@{}
    $names=@('ex_dtchdt_m_00','sc_slow_demon_bodyuppergen_mr1_000_o_full','sc_slow_demon_bodylowergen_mr1_000_o_full','sc_slow_demon_head_mr1_gen_000_o_full','sc_slow_demon_head_mr1_gen_000_o_eyes_full','schelmetdemon_mr1_000_regular_ws00_full','schornsdemon_mr1_000_regular_ws00_full','scloweraccsdemon_mr1_001_regular_ws00_full','scupperaccsdemon_mr1_001_regular_ws00_full')
    foreach($n in $names){
        $targets[$n]=$n
        foreach($kind in 'name64','joaat'){
            $v=& $tool hash $kind $n
            if($LASTEXITCODE -ne 0){throw 'Hash lookup failed.'}
            foreach($tok in @(Tokens "$v")){$targets[$tok]=$n}
        }
    }
    function ErrorKind([string]$log){
        switch -Regex ($log){
            'not in |no such entry|no archive file' {return 'entry_not_found'}
            'PSIN|PSO|schema|struct|block' {return 'metadata_decode_failed'}
            'key|decrypt|cipher|encrypt' {return 'archive_decode_failed'}
            'denied|permission|access' {return 'access_failed'}
            'memory|allocat' {return 'memory_failed'}
            default {return 'native_reader_error'}
        }
    }
    function ReadXml([string]$archive,[string]$entry,[hashtable]$keys){
        $hash=((& $tool hash name64 $entry) -replace '^0x','').Trim().ToLowerInvariant()
        if($LASTEXITCODE -ne 0 -or $hash -notmatch '^[0-9a-f]{16}$'){throw 'Entry hash lookup failed.'}
        $result=@{entry=$entry;hash=$hash;status='unavailable';matches=@();attempts=@()}
        $archives=@($archive)+@('packs.rpf','data.rpf','common.rpf'|Where-Object{$_ -ne $archive})
        foreach($candidate in $archives){
            $archiveFile=Join-Path $GameDirectory $candidate
            if(!(Test-Path -LiteralPath $archiveFile -PathType Leaf)){continue}
            $dest=Join-Path $temp ([guid]::NewGuid().ToString('N'))
            New-Item -ItemType Directory -Path $dest|Out-Null
            $err=Join-Path $dest 'reader-errors.txt'
            Write-Host "Locating $entry in $candidate..."
            $ErrorActionPreference='Continue'
            $lines=@(& $tool --exe $exe --json ls $archiveFile 2> $err|Where-Object{"$_" -match ('"hash"\s*:\s*"'+$hash+'"')})
            $code=$LASTEXITCODE
            $ErrorActionPreference='Stop'
            if($code -ne 0){
                $result.attempts+=@{archive=$candidate;stage='list';exit=$code;error=(ErrorKind (Get-Content -LiteralPath $err -Raw))}
                continue
            }
            $hits=@(FindEntry $lines $hash)
            if($hits.Count -ne 1){
                $matchStatus=if($hits.Count -eq 0){'hash_not_found'}else{'ambiguous_hash'}
                $result.attempts+=@{archive=$candidate;stage='list';status=$matchStatus}
                continue
            }
            $hit=$hits[0]
            $result.archive=$candidate;$result.entryType=$hit.type;$result.entrySize=$hit.size
            # Use the actual extension from the archive index, if any, and its exact hash.
            $leaf=$hash
            if($hit.type){
                if($hit.type -notmatch '^[a-zA-Z0-9]{1,12}$'){throw 'Unexpected archive entry type.'}
                $leaf+='.'+$hit.type
            }
            $full=Join-Path $archiveFile $leaf
            Write-Host "Reading $entry (archive type: $($hit.type))..."
            $ErrorActionPreference='Continue'
            $log=@(& $tool --exe $exe convert $full -o $dest 2> $err)
            $code=$LASTEXITCODE
            $ErrorActionPreference='Stop'
            if($code -ne 0){
                $result.attempts+=@{archive=$candidate;stage='convert';exit=$code;type=$hit.type;error=(ErrorKind (Get-Content -LiteralPath $err -Raw))}
                $result.status='conversion_failed'
                continue
            }
            $xml=@(Get-ChildItem -LiteralPath $dest -Filter '*.xml' -Recurse -File)
            if($xml.Count -ne 1){$result.status='no_single_xml';$result.attempts+=@{archive=$candidate;stage='convert';status='no_single_xml'};continue}
            $kind=XmlStatus $xml[0].FullName
            if($kind -ne 'instance_xml'){$result.status=$kind;$result.attempts+=@{archive=$candidate;stage='convert';status=$kind};continue}
            try{$result.matches=@(Scan $xml[0].FullName $keys)}catch{
                $result.status='scan_failed';$result.attempts+=@{archive=$candidate;stage='scan';error='xml_parse_or_size_limit'}
                continue
            }
            $result.status='read';$result.attempts+=@{archive=$candidate;stage='scan';status='read'}
            return $result
        }
        return $result
    }
    $kits=ReadXml 'packs.rpf' 'packs/base/data/character_kits_streamed' $targets
    $presetKeys=@{}
    foreach($row in $kits.matches){foreach($ctx in $row.contexts){foreach($f in $ctx.fields){
        if($f.field -eq 'GarmentPreset' -and $f.value -notin @('0','0x00000000')){
            foreach($tok in @(Tokens $f.value)){$presetKeys[$tok]='kit garment preset'}
        }
    }}}
    $presets=if($presetKeys.Count){ReadXml 'data.rpf' 'data/pedgarmentpresets_v2' $presetKeys}else{@{entry='data/pedgarmentpresets_v2';status='no_kit_preset_match';matches=@()}}
    $output=Join-Path $PSScriptRoot ('REZ85-Material-Check-'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'.json')
    @{format=2;read_only=$true;reader='vicerpf 0.6.0';kits=$kits;presets=$presets;note='Contexts are nearby scalar references, not proof of the active material variant.'}|ConvertTo-Json -Depth 15|Set-Content -LiteralPath $output -Encoding UTF8
    Write-Host "Report: $output"
    Write-Host "Kit matches: $($kits.matches.Count); preset matches: $($presets.matches.Count). Send only the JSON report. Nothing was installed."
}finally{
    if(Test-Path -LiteralPath $temp){Remove-Item -LiteralPath $temp -Recurse -Force}
}
