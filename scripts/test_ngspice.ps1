# Test ngspice batch mode
$circuit = "test/simple_ngspice_test.cir"
$ngspice = "C:\Program Files\ngspice\bin\ngspice.exe"

Write-Host "Running ngspice in batch mode..."
Write-Host "Circuit: $circuit"

# Run with proper batch mode flags
Start-Process -FilePath $ngspice -ArgumentList "-b", "-r", "output.raw", $circuit -Wait -NoNewWindow -PassThru

Write-Host "Exit code: $LASTEXITCODE"
