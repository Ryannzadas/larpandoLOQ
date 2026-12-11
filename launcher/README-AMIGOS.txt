================================================================
  larpandoLOQ - Fork otimizado para Lenovo LOQ / 4 GB VRAM
  https://github.com/Ryannzadas/larpandoLOQ
================================================================

COMO INSTALAR EM 1 MINUTO:

1. Extraia esta pasta FORA do OneDrive (recomendado: D:\Larp).
2. Abra o arquivo:  larpandoLOQ-launcher.exe
   (o launcher usa o Microsoft Edge WebView2, que ja vem no Windows 10/11;
   se a janela nao abrir, instale o "WebView2 Runtime" no site da Microsoft.)
3. Va na aba "Setup do PC":
   - Clique em "Procurar..." e selecione a pasta do jogo
     (a pasta que contem game_scarlett_master.exe).
   - Se voce ainda nao tem D3D12\, dlss\ e fsr\ dentro de bin\,
     clique em "Importar DLLs de outra pasta do Larp..." e aponte
     para uma pasta do Larp oficial (pode importar seus saves juntos!).
   - Clique em "Aplicar NVIDIA Shader Heap 1024 MiB (Admin)" e
     "Adicionar exclusao no Defender p/ cache\ (Admin)".
4. Volte na aba "Perfis" (ou "Jogar"):
   - Escolha o perfil "LOQ 4 GB Turbo (Sem RT)" (ou o do seu PC).
   - Clique em JOGAR!

5. Atualizacoes automaticas:
   - O launcher checa novas versoes no GitHub automaticamente ao abrir.
   - Quando sair uma versao nova, clique em "Atualizar e Reiniciar":
     ele baixa, atualiza o larp.exe e o proprio launcher, reinicia sozinho
     e mostra na tela o que mudou — sem mexer nos seus saves ou cache!

DICAS IMPORTANTES PARA 4 GB VRAM + 16 GB RAM:
- Desative o NVIDIA Overlay no NVIDIA App (economiza ~415 MB de VRAM!).
- Na tomada, coloque o Lenovo LOQ em Modo Desempenho (Fn + Q, LED vermelho).
- Em PCs com 16 GB de RAM, configure um Pagefile de 16-32 GB no SSD D:
  (ha um botao direto em Setup & PC -> Abrir Memoria Virtual).
- A primeira abertura compila o cache uma vez (~6-10 min); depois abre em ~20s.
