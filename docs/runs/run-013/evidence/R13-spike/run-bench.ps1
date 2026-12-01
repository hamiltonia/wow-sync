$b = 'D:\WoWSyncLab\R13-spike\bench\target\release\bench.exe'
$w = 'D:\WoWSyncLab\R13-spike\work'
New-Item -ItemType Directory -Force $w | Out-Null
$cands = @(@('zipdeflate',6),@('zipdeflate',1),@('zipzstd',3),@('tarzstd',1),@('tarzstd',3),@('tarzstd',9))
foreach ($tree in 'Account','AddOns') {
  $src = "D:\WoWSyncLab\R13-spike\src\$tree"
  foreach ($c in $cands) {
    for ($run = 1; $run -le 3; $run++) {
      $arc = "$w\$tree-$($c[0])-$($c[1]).arc"; $dest = "$w\out"
      Remove-Item $arc -ErrorAction SilentlyContinue; Remove-Item $dest -Recurse -Force -ErrorAction SilentlyContinue
      "[$tree $($c[0]) L$($c[1]) run$run]"
      & $b create $c[0] $c[1] $src $arc
      & $b hash $arc
      & $b extract $c[0] $arc $dest
      if ($run -eq 1) { & $b verify $src $dest }
      Remove-Item $dest -Recurse -Force
      if ($run -eq 3 -and $tree -eq 'AddOns') { Move-Item $arc "$w\keep-$($c[0])-$($c[1]).arc" } else { Remove-Item $arc }
    }
  }
}
'DONE'
