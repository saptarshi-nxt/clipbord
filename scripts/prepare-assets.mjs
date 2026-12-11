import sharp from 'sharp';
import {writeFile} from 'node:fs/promises';
for(const [name,width,height] of [['empty-history',800,600],['empty-folder',800,600],['welcome',1200,800],['locked',800,600]]){
 const data=await sharp(`assets/${name}.png`).resize(width,height,{fit:'contain',background:{r:0,g:0,b:0,alpha:0}}).png().toBuffer();
 await writeFile(`assets/${name}.png`,data);
}
await sharp('assets/icon.png').resize(32,32).toFile('src-tauri/icons/tray.png');
const badge=Buffer.from('<svg width="32" height="32"><circle cx="24" cy="24" r="8" fill="#ffb020"/><path d="M22 20v8m4-8v8" stroke="#171a21" stroke-width="2"/></svg>');
await sharp('src-tauri/icons/tray.png').composite([{input:badge}]).toFile('src-tauri/icons/tray-paused.png');
console.log('Prepared transparent illustrations and both tray states.');
