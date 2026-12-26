// 재료 바꾸기·살펴보기 — 공개 재료(FBX·OBJ)를 glb 하나로. 굽기는 glb 만 받는다.
// 브라우저에서만 돈다(three 의 불러오기·내보내기).
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { FBXLoader } from 'three/addons/loaders/FBXLoader.js';
import { OBJLoader } from 'three/addons/loaders/OBJLoader.js';
import { MTLLoader } from 'three/addons/loaders/MTLLoader.js';
import { GLTFExporter } from 'three/addons/exporters/GLTFExporter.js';
import { canon } from './humanoid.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

/** 바이트 → { scene, animations } (kind: glb | fbx | obj) */
export async function load(buf, kind, mtlText, base = '') {
  if (kind === 'glb') {
    const g = await new GLTFLoader().parseAsync(buf, base); // base: 바깥 그림(Textures/…)을 찾을 곳
    return { scene: g.scene, animations: g.animations };
  }
  if (kind === 'fbx') {
    const o = new FBXLoader().parse(buf, '');
    return { scene: o, animations: o.animations || [] };
  }
  if (kind === 'obj') {
    const l = new OBJLoader();
    if (mtlText) {
      const m = new MTLLoader().parse(mtlText, '');
      m.preload();
      l.setMaterials(m);
    }
    const o = l.parse(new TextDecoder().decode(buf));
    return { scene: o, animations: [] };
  }
  throw new Error('모르는 형식 ' + kind);
}

/** 재료 살펴보기: 동작 이름·길이, 뼈 이름, 모양 키, 마디 이름, 크기 */
export async function inspect(buf, kind, mtlText) {
  const { scene, animations } = await load(buf, kind, mtlText);
  scene.updateMatrixWorld(true);
  const bones = [], morphs = [], nodes = [], mats = new Set();
  const v = new THREE.Vector3();
  scene.traverse(o => {
    if (o.isBone) bones.push(`${o.name}@${o.getWorldPosition(v).toArray().map(x => Math.round(x * 100) / 100).join(',')}<${o.parent?.name || ''}`);
    else nodes.push(`${o.type}:${o.name}`);
    if (o.geometry) nodes.push(`attrs:${o.name}:${Object.keys(o.geometry.attributes).join("/")}:vc=${[].concat(o.material).map(m => m.vertexColors).join("/")}`);
    if (o.morphTargetDictionary) morphs.push({ mesh: o.name, keys: Object.keys(o.morphTargetDictionary) });
    if (o.material) [].concat(o.material).forEach(m => mats.add(`${m.type}:${m.name}:${m.color ? m.color.getHexString() : ''}`));
  });
  const box = new THREE.Box3().setFromObject(scene);
  return {
    clips: animations.map(a => ({ name: a.name, secs: +a.duration.toFixed(2), tracks: a.tracks.length })),
    bones, morphs, nodes: nodes.slice(0, 80), mats: [...mats],
    box: { min: box.min.toArray().map(v => +v.toFixed(3)), max: box.max.toArray().map(v => +v.toFixed(3)) },
  };
}

/** 바꾸기 → glb 바이트. opt.keep: 남길 동작 이름(없으면 모두, ['none'] 이면 하나도 안 남김), opt.color: 흰 재질에 줄 색(FBX 내보내기에서 색이 빠진 재료),
 *  opt.mixamo: 사람형 뼈 이름을 Mixamo 식(mixamorig:Hips …)으로 — 힉스필드 Meshy 결과 같은 시험 재료 만들기
 *  opt.shape: 뼈·이름 없는 한 덩어리 모양으로 — 힉스필드 Tripo·Hunyuan·Rodin 결과 같은 시험 재료 만들기 */
export async function toGlb(buf, kind, mtlText, opt = {}) {
  const { scene, animations } = await load(buf, kind, mtlText, opt.base);
  if (opt.mixamo) {
    // 뼈 이름을 바꾸면 동작 줄(track)이 가리키는 이름도 같이 바꿈(안 그러면 동작이 아무것도 안 움직임)
    const ren = new Map();
    scene.traverse(o => { const c = o.isBone && canon(o.name); if (c) { ren.set(o.name, `mixamorig${c}`); o.name = `mixamorig${c}`; } });
    for (const a of animations) for (const t of a.tracks) { const i = t.name.lastIndexOf('.'); const n = t.name.slice(0, i); if (ren.has(n)) t.name = ren.get(n) + t.name.slice(i); }
  }
  scene.traverse(o => {
    if (!o.isMesh) return;
    // FBX·OBJ 의 옛 재질(Phong·Lambert)을 glb 기본 재질로 — 굽기에서 모든 재료가 같은 빛을 받게
    o.material = [].concat(o.material).map(m => m.isMeshStandardMaterial ? m
      : new THREE.MeshStandardMaterial({ color: opt.color && (!m.color || m.color.getHex() === 0xffffff) ? new THREE.Color(opt.color) : m.color ? m.color.clone() : 0xffffff, map: m.map || null, vertexColors: !!m.vertexColors, roughness: 0.75, metalness: 0, name: m.name }));
    if (o.material.length === 1) o.material = o.material[0];
  });
  if (opt.shape) {
    // 뼈대 없는 모양(힉스필드 Tripo·Hunyuan·Rodin 결과처럼): 뼈로 굽힌 몸을 처음 자세 그대로 굳히고 모든 조각을 이름 없는 한 덩어리로
    const out = new THREE.Scene(), geos = [], mats = [];
    scene.updateMatrixWorld(true);
    scene.traverse(o => {
      if (!o.isMesh || !o.visible) return;
      let g = o.geometry.clone();
      if (o.isSkinnedMesh) {
        const p = g.attributes.position, v = new THREE.Vector3();
        for (let i = 0; i < p.count; i++) { v.fromBufferAttribute(p, i); o.applyBoneTransform(i, v); p.setXYZ(i, v.x, v.y, v.z); } // 결과는 메시 공간
        g.deleteAttribute('skinIndex'); g.deleteAttribute('skinWeight');
      }
      g.applyMatrix4(o.matrixWorld);
      if (g.index) g = g.toNonIndexed();
      for (const m of [].concat(o.material)) { geos.push(g); mats.push(m); break; } // 조각마다 재질 하나(여러 재질 조각은 첫 재질)
    });
    const keep = ['position', 'normal', 'uv', 'color'].filter(a => geos.every(g => g.attributes[a]));
    for (const g of geos) for (const a of Object.keys(g.attributes)) if (!keep.includes(a)) g.deleteAttribute(a);
    for (const g of geos) for (const k of Object.keys(g.morphAttributes)) delete g.morphAttributes[k];
    const merged = mergeGeometries(geos, true);
    merged.computeVertexNormals();
    out.add(new THREE.Mesh(merged, mats));
    return new Uint8Array(await new GLTFExporter().parseAsync(out, { binary: true, onlyVisible: true }));
  }
  const clips = opt.keep ? animations.filter(a => opt.keep.includes(a.name)) : animations;
  const out = await new GLTFExporter().parseAsync(scene, { binary: true, animations: clips, onlyVisible: true });
  return new Uint8Array(out);
}
