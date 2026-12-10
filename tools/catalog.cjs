// Input: Craft of Exile /json/data/main/poec_data.json and /json/data/lang/poec_lang.us.json
const fs = require('node:fs')
function read(path) {
  return JSON.parse(fs.readFileSync(path,'utf8').replace(/^\w+=/, '').trim().replace(/;$/, ''))
}
const data = read(process.argv[2]), lang = read(process.argv[3])
const catalog = {}
for (const {id_base:id,id_bgroup:group,is_legacy} of data.bases.seq) {
  if (+is_legacy || +group>12) continue
  const category = ({9:'Jewel',10:'Flask',11:'Map',12:'Jewel'})[group] || 'Item'
  const items = data.bitems.seq.filter(b=>b.id_base===id)
  const names = [...new Set(items.map(b=>b.name_bitem))]
  const blocked = Object.fromEntries(items.filter(b=>b.tgb).map(b=>[b.name_bitem,JSON.parse(b.tgb)]))
  if(category==='Map') names.push('Map')
  const mods = {}
  for(const m of data.modifiers.seq) {
    const key=m.id_modifier
    if(m.id_mgroup!='1'||!['prefix','suffix'].includes(m.affix)) continue
    const rows=(data.tiers[key]?.[id]||[]).filter(t=>+t.weighting>0).reverse()
    const tiers=rows.map(t=>[+t.ilvl,t.nvalues||''])
    const tags=(m.mtypes||'').split('|').filter(Boolean).map(Number)
    const excluded=Object.keys(blocked).filter(name=>blocked[name].some(tag=>tags.includes(tag)))
    if(tiers.length) mods[key]={name:lang.mod[key]||m.name_modifier,side:+(m.affix==='suffix'),tiers,weights:rows.map(t=>+t.weighting),excluded}
  }
  if(names.length && Object.keys(mods).length) catalog[lang.base[id]]={category,names,mods,map_group:category==='Map'?lang.base[id]:undefined}
}
// Reject longer names from other pools, e.g. Bone Ring matching the generic Ring.
const allNames=Object.values(catalog).flatMap(b=>b.names)
for (const b of Object.values(catalog)) {
  if(b.category==='Item') b.foreign_names=allNames.filter(n=>!b.names.includes(n)&&b.names.some(k=>(' '+n+' ').includes(' '+k+' ')))
}
fs.writeFileSync('src/catalog.json',JSON.stringify(catalog))
